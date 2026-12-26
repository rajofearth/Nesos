// Unified GPU-instanced shader for river life in `downs`:
//   kind 0 = mossy wet riverbank/riverbed boulders (darkened glossy wet waterline + mossy cap)
//   kind 1 = swaying emergent bank reeds & cattails
//   kind 2 = floating lily pads & creamy water-lily blossoms
//   kind 3 = downstream-trailing submerged swaying water-weeds (refracted through opaque water)
//   kind 4 = schooling river fish (tail-swish vertex wave + refracted underwater water-tint compositing)

#import bevy_pbr::{
    forward_io::Vertex,
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> sun_kind: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> breeze: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> sky: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var diffuse_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var samp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var shade_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var wind_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var cloud_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var sky_radiance: texture_2d<f32>;

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) prop_info: vec3<f32>, // (seed, dist, sub_depth)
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
    return max(mix(day_ir, dusk_ir, dusk), vec3<f32>(0.06));
}

fn eval_sky(dir: vec3<f32>, dusk: f32) -> vec3<f32> {
    let az = atan2(dir.z, dir.x);
    let el = asin(clamp(dir.y, 0.0, 1.0));
    let v_half = clamp((511.5 - el * 325.94932) / 1024.0, 0.001, 0.499);
    let u_day = fract((az + 0.68) * 0.159154943 + 0.5949707);
    let u_dusk = fract((az + 0.864) * 0.159154943 + 0.6130371);
    let c_day = textureSampleLevel(sky_radiance, samp, vec2<f32>(u_day, v_half), 0.0).rgb;
    let c_dusk = textureSampleLevel(sky_radiance, samp, vec2<f32>(u_dusk, v_half + 0.5), 0.0).rgb;
    return mix(c_day, c_dusk, dusk);
}

@vertex
fn vertex(v: Vertex) -> Varyings {
    var o: Varyings;
    let m = mesh_functions::get_world_from_local(v.instance_index);
    let root = m[3].xyz;
    let kind = sun_kind.w;
    let t = breeze.z;
    let seed = fract(dot(root.xz, vec2<f32>(0.271, 0.522)));

    var local_p = v.position;
    // Kind 4: Schooling river fish — smooth lateral S-wave tail swish in local X
    if kind > 3.5 {
        let u = clamp(v.uv.x, 0.0, 1.0);
        let phase = seed * 6.283185 + t * 9.8;
        let amp = 0.012 + 0.048 * u * u;
        local_p.x += sin(phase - u * 5.2) * amp;
    }

    var p = mesh_functions::mesh_position_local_to_world(m, vec4<f32>(local_p, 1.0)).xyz;
    let n = normalize((m * vec4<f32>(v.normal, 0.0)).xyz);
    let dist = distance(root.xz, view.world_position.xz);

    // Kind 1: Emergent bank reeds — wind-driven sway
    if kind > 0.5 && kind < 1.5 {
        let h = clamp(v.uv.y, 0.0, 1.0);
        let w_uv = clamp((root.xz - breeze.xy) / sky.w + 0.5, vec2<f32>(0.01), vec2<f32>(0.99));
        let wind = textureSampleLevel(wind_tex, samp, w_uv, 0.0).xy;
        let flutter = sin(dot(p, vec3<f32>(4.5, 1.8, 3.7)) - t * 3.4 + seed * 6.283);
        let sway = wind * breeze.w * (0.15 * h * h) * (0.76 + 0.24 * flutter);
        p += vec3<f32>(sway.x, -length(sway) * 0.22, sway.y);
    }

    // Kind 2: Floating lily pads — ride above the river surface swell with gentle bob
    if kind > 1.5 && kind < 2.5 {
        let near = 1.0 - smoothstep(18.0, 75.0, dist);
        let swell_y = sin(p.x * 0.55 + p.z * 0.42 - t * 2.2) * 0.025 * near;
        let bob = sin(t * 1.9 + seed * 6.283 + p.x * 1.4) * 0.005;
        p.y += swell_y + bob + 0.036;
    }

    // Kind 3: Submerged water-weeds — undulating downstream current sway, kept submerged
    if kind > 2.5 && kind < 3.5 {
        let u = clamp(v.uv.y, 0.0, 1.0);
        let wave_x = sin(t * 2.6 - u * 5.2 + seed * 6.283) * 0.16 * u;
        let wave_y = cos(t * 2.1 - u * 4.4 + seed * 4.1) * 0.05 * u;
        p.x += wave_x;
        p.y = min(p.y + wave_y, -0.06);
    }

    var clip_world = p;
    var sub_depth = max(-p.y, 0.0);

    // Zero-copy underwater refraction projection for submerged weeds & fish (kinds 3 & 4):
    // Move clip-space depth along the eye ray to sit just in front of the opaque water surface
    // (ordered by actual underwater depth) while remaining occluded by emergent boulders, banks,
    // reeds, grass, and floating lily pads — and add subtle water-ripple refraction shimmer!
    if kind > 2.5 && p.y < 0.0 && view.world_position.y > 0.08 {
        let near = 1.0 - smoothstep(18.0, 75.0, dist);
        let surf_y = sin(p.x * 0.55 + p.z * 0.42 - t * 2.2) * 0.025 * near;
        let eye_to_p = p - view.world_position;
        let t_hit = clamp((surf_y - view.world_position.y) / min(eye_to_p.y, -0.001), 0.05, 0.999);
        let p_surf = view.world_position + eye_to_p * t_hit;
        let to_eye_dir = normalize(-eye_to_p);
        // Shallow fish get slightly larger forward bias than deeper weeds so depth ordering stays exact
        let ray_bias = max(0.055 - sub_depth * 0.014, 0.018);
        let shimmer = vec2<f32>(
            sin(p_surf.x * 3.8 + p_surf.z * 2.9 - t * 3.2),
            cos(p_surf.z * 4.1 - p_surf.x * 2.4 - t * 2.7),
        ) * (0.018 * min(sub_depth, 0.9));
        clip_world = p_surf + to_eye_dir * ray_bias + vec3<f32>(shimmer.x, 0.0, shimmer.y);
    }

    o.world_pos = p;
    o.uv = v.uv;
    o.normal = n;
    o.prop_info = vec3<f32>(seed, dist, sub_depth);
    o.clip = position_world_to_clip(clip_world);

    let max_dist = select(select(76.0, 56.0, kind > 0.5 && kind < 3.5), 48.0, kind > 3.5);
    if dist > max_dist {
        o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    }
    return o;
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4<f32> {
    let p = in.world_pos;
    let seed = in.prop_info.x;
    let dist = in.prop_info.y;
    let sub_depth = in.prop_info.z;
    let kind = sun_kind.w;
    let t = breeze.z;

    let sun_dir = normalize(sun_kind.xyz);
    let dusk = 1.0 - smoothstep(0.08, 0.36, sun_dir.y);
    let sun_col = mix(vec3<f32>(1.65, 1.48, 1.24), vec3<f32>(2.10, 0.96, 0.42), dusk);

    let eye = view.world_position - p;
    let eye_dist = length(eye);
    let V = eye / max(eye_dist, 0.001);

    let canopy = textureSampleLevel(shade_tex, samp, fract(p.xz / 1024.0), 0.0);
    let clouds = textureSampleLevel(cloud_tex, samp, fract(p.xz / 520.0 - sky.xy), 0.0).r;
    let csh = (1.0 - 0.70 * canopy.r) * (1.0 - 0.34 * smoothstep(0.84 - sky.z, 1.12 - sky.z, clouds));

    var N = normalize(in.normal);
    if dot(N, V) < 0.0 {
        N = -N;
    }

    var albedo = vec3<f32>(0.25);
    var spec_boost = 0.0;
    var spec_pow = 36.0;
    var trans = 0.0;
    var wet_refl = 0.0;

    if kind < 0.5 {
        // Kind 0: Mossy wet riverbank & riffle boulders
        let tex = textureSample(diffuse_tex, samp, in.uv * 1.15).rgb;
        // Bright natural limestone/chalk river rock with lush moss caps on dry upward faces
        let stone_tint = mix(vec3<f32>(0.88, 0.87, 0.82), vec3<f32>(1.02, 0.98, 0.88), seed);
        let dry_moss = smoothstep(0.08, 0.34, p.y) * smoothstep(0.35, 0.80, N.y + seed * 0.22);
        let moss_col = vec3<f32>(0.26, 0.40, 0.13) * (0.78 + 0.44 * tex.g);
        albedo = mix(tex * stone_tint, moss_col, dry_moss * 0.80);

        // Darkened glossy wet lower waterline band (+0.28 m with organic noise)
        let wet_line = 0.26 + 0.07 * sin(p.x * 3.1 + p.z * 2.7 + seed * 6.28);
        let wetness = 1.0 - smoothstep(wet_line - 0.16, wet_line + 0.08, p.y);
        albedo *= mix(1.0, 0.52, wetness);
        let algae = smoothstep(-0.32, -0.02, p.y) * (1.0 - smoothstep(0.02, 0.18, p.y));
        albedo = mix(albedo, albedo * vec3<f32>(0.74, 0.90, 0.54), algae * 0.48);
        spec_boost = 0.65 * wetness * smoothstep(-0.08, 0.04, p.y);
        spec_pow = 76.0;
        wet_refl = 0.24 * wetness * smoothstep(-0.04, 0.05, p.y);
    } else if kind < 1.5 {
        // Kind 1: Emergent bank reeds & velvety brown cattails
        if in.uv.x < 0.0 {
            let fuzz = 0.85 + 0.15 * sin(in.uv.y * 65.0 + seed * 12.0);
            albedo = vec3<f32>(0.18, 0.10, 0.042) * fuzz;
        } else {
            let h = clamp(in.uv.y, 0.0, 1.0);
            let midrib = 1.0 - abs(in.uv.x * 2.0 - 1.0);
            let root_col = vec3<f32>(0.065, 0.115, 0.036);
            let body_col = mix(vec3<f32>(0.135, 0.215, 0.058), vec3<f32>(0.195, 0.245, 0.075), seed);
            let tip_col = vec3<f32>(0.27, 0.24, 0.095);
            albedo = mix(root_col, body_col, smoothstep(0.0, 0.45, h));
            albedo = mix(albedo, tip_col, smoothstep(0.68, 1.0, h) * 0.55);
            albedo *= 0.88 + 0.22 * midrib;
            trans = 0.30 * max(dot(-V, sun_dir), 0.0) * smoothstep(0.2, 0.9, h);
        }
        N = normalize(N + vec3<f32>(0.0, 0.35, 0.0));
    } else if kind < 2.5 {
        // Kind 2: Floating lily pads & creamy water-lily blossoms
        if in.uv.x < 0.0 {
            if in.uv.y < 0.0 {
                albedo = vec3<f32>(0.85, 0.64, 0.14);
            } else {
                albedo = mix(vec3<f32>(0.78, 0.74, 0.62), vec3<f32>(0.94, 0.92, 0.84), in.uv.y);
                trans = 0.28 * max(dot(-V, sun_dir), 0.0);
            }
        } else {
            let r = clamp(in.uv.x, 0.0, 1.0);
            let vein = 0.5 + 0.5 * sin(in.uv.y * 56.0);
            let inner = mix(vec3<f32>(0.095, 0.185, 0.055), vec3<f32>(0.135, 0.215, 0.068), seed);
            let edge_tint = vec3<f32>(0.20, 0.15, 0.058);
            albedo = mix(inner, edge_tint, smoothstep(0.76, 1.0, r) * 0.52);
            albedo *= 0.90 + 0.18 * vein * (1.0 - r * 0.4);
            spec_boost = 0.38;
            spec_pow = 48.0;
        }
    } else if kind < 3.5 {
        // Kind 3: Submerged streaming water-weeds
        let u = clamp(in.uv.y, 0.0, 1.0);
        let dark_root = vec3<f32>(0.032, 0.088, 0.038);
        let olive_tip = mix(vec3<f32>(0.075, 0.175, 0.058), vec3<f32>(0.115, 0.205, 0.055), seed);
        albedo = mix(dark_root, olive_tip, smoothstep(0.0, 0.85, u));
    } else {
        // Kind 4: Schooling river fish (brown trout / chub countershading)
        if in.uv.y < 0.0 {
            albedo = vec3<f32>(0.11, 0.12, 0.085);
        } else {
            let dorsal = clamp(in.uv.y, 0.0, 1.0);
            let along = clamp(in.uv.x, 0.0, 1.0);
            let belly = vec3<f32>(0.52, 0.54, 0.46);
            let flank = mix(vec3<f32>(0.36, 0.33, 0.21), vec3<f32>(0.46, 0.38, 0.22), seed);
            let back = vec3<f32>(0.095, 0.118, 0.072);
            albedo = mix(belly, flank, smoothstep(0.16, 0.52, dorsal));
            albedo = mix(albedo, back, smoothstep(0.54, 0.88, dorsal));
            let spots = sin(along * 42.0 + seed * 19.0) * sin(dorsal * 24.0);
            albedo *= 0.92 + 0.14 * smoothstep(0.25, 0.8, spots);
            spec_boost = 0.85 * (1.0 - smoothstep(0.68, 0.95, dorsal));
            spec_pow = 38.0;
        }
    }

    let fill = sky_irradiance(N, dusk) * mix(vec3<f32>(1.0), vec3<f32>(0.62, 0.74, 0.84), canopy.b);
    let ndl = max(dot(N, sun_dir), 0.0);
    let H = normalize(sun_dir + V);
    let spec = pow(max(dot(N, H), 0.0), spec_pow) * spec_boost * csh;
    var color = albedo * (fill + sun_col * csh * (ndl + trans)) + sun_col * spec;

    if wet_refl > 0.01 {
        let ndv_w = clamp(dot(V, N), 0.0, 1.0);
        let f_wet = 0.04 + 0.96 * pow(1.0 - ndv_w, 4.0);
        color = mix(color, fill * 1.45, wet_refl * f_wet);
    }

    // For submerged water-weeds & fish (kinds 3 & 4), composite matching water Beer absorption,
    // sunlit caustics, and water-surface Fresnel sky reflection so they sit naturally beneath the water!
    if kind > 2.5 && sub_depth > 0.001 {
        let caustic_p = p.xz * 2.4 - vec2<f32>(0.0, t * 1.15);
        let c1 = sin(caustic_p.x * 2.2 + sin(caustic_p.y * 1.8 + t * 1.4));
        let c2 = cos(caustic_p.y * 2.3 - sin(caustic_p.x * 1.7 - t * 1.1));
        let caustic = pow(clamp(0.5 + 0.5 * c1 * c2, 0.0, 1.0), 3.0) * (1.0 - smoothstep(0.2, 1.6, sub_depth));
        color += albedo * sun_col * csh * caustic * 1.15;

        // Rippled water surface normal above the submerged object
        let w_slope = vec2<f32>(
            sin(p.x * 3.1 + p.z * 2.4 - t * 2.5),
            cos(p.z * 3.4 - p.x * 2.1 - t * 2.1),
        ) * 0.055;
        let Nw = normalize(vec3<f32>(w_slope.x, 1.0, w_slope.y));
        let Rw = reflect(-V, Nw);
        let ndv_w = clamp(dot(V, Nw), 0.0, 1.0);
        // Keep close fish & submerged weeds naturally readable beneath the water surface reflection
        let fresnel_base = 0.02 + 0.98 * pow(1.0 - ndv_w, 5.0);
        let fresnel_scale = select(
            mix(0.48, 0.84, smoothstep(10.0, 42.0, dist)),
            mix(0.36, 0.78, smoothstep(10.0, 40.0, dist)),
            kind > 3.5,
        );
        let fresnel = fresnel_base * fresnel_scale;

        let sub_path = min(sub_depth, 1.25) / max(ndv_w, 0.38);
        let trans_rgb = exp(-vec3<f32>(0.68, 0.36, 0.48) * sub_path);
        let deep_water = vec3<f32>(0.022, 0.036, 0.024) * csh;
        let under_col = mix(deep_water, color, trans_rgb);

        let refl_col = eval_sky(Rw, dusk) * vec3<f32>(0.86, 0.89, 0.85);
        let align = max(dot(Rw, sun_dir), 0.0);
        let glint = sun_col * (pow(align, 380.0) * 1.05 + pow(align, 36.0) * 0.07) * csh;
        color = mix(under_col, refl_col, clamp(fresnel, 0.0, 0.85)) + glint;
    }

    // Exact Downs distance fog
    let fog_day = vec3<f32>(0.54, 0.61, 0.70);
    var fog_col = mix(fog_day, vec3<f32>(0.84, 0.59, 0.42), dusk * 0.88);
    let sun_dot = max(dot(-V, sun_dir), 0.0);
    fog_col += vec3<f32>(1.0, 0.82, 0.56) * pow(sun_dot, 8.0) * (0.06 + 0.32 * dusk);
    let fog_d = max(eye_dist - 78.0, 0.0);
    let fog_t = 1.0 - exp(-fog_d * 0.00125 * 1.12);
    color = mix(color, fog_col, clamp(fog_t, 0.0, 0.94));

    return vec4<f32>(color, 1.0);
}
