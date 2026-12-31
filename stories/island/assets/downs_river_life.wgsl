// Unified GPU-instanced shader for river life in `downs`:
//   kind 0 = mossy wet riverbank/riverbed boulders (darkened glossy wet waterline + mossy cap)
//   kind 1 = swaying emergent bank reeds & cattails
//   kind 2 = floating lily pads & creamy water-lily blossoms
//   kind 3 = downstream-trailing submerged swaying water-weeds (submerged)
//   kind 4 = schooling river fish, kind 5 = soft projected bed shadows

#import "downs_water.wgsl"::{apparent_position, underwater}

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
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var<uniform> daylight: f32;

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

@vertex
fn vertex(v: Vertex) -> Varyings {
    var o: Varyings;
    let m = mesh_functions::get_world_from_local(v.instance_index);
    let root = m[3].xyz;
    let kind = sun_kind.w;
    let t = breeze.z;
    // Motion should not cycle the fish's markings or reverse its tail beat.
    let seed = select(fract(dot(root.xz, vec2<f32>(0.271, 0.522))),
                      fract(length(m[0].xyz) * 4.17), kind > 3.5);

    var local_p = v.position;
    // Kind 4: Schooling river fish — smooth lateral S-wave tail swish in local X
    if kind > 3.5 && kind < 4.5 {
        let u = clamp(v.uv.x, 0.0, 1.0);
        let phase = seed * 6.283185 + t * 9.8;
        let amp = 0.012 + 0.048 * u * u;
        local_p.x += sin(phase - u * 5.2) * amp;
    }

    var p = mesh_functions::mesh_position_local_to_world(m, vec4<f32>(local_p, 1.0)).xyz;
    // Exact inverse-transpose normal transform for non-uniformly scaled TRS instances.
    let c0 = m[0].xyz;
    let c1 = m[1].xyz;
    let c2 = m[2].xyz;
    let n = normalize(
        c0 * (v.normal.x / max(dot(c0, c0), 1e-6))
      + c1 * (v.normal.y / max(dot(c1, c1), 1e-6))
      + c2 * (v.normal.z / max(dot(c2, c2), 1e-6))
    );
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

    let sub_depth = max(-p.y, 0.0);
    let clip_world = apparent_position(p, view.world_position, t);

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

    if kind > 4.5 {
        // A soft tapered silhouette on the bed. Depth testing keeps it
        // behind weeds, fish and any stone between the camera and the bed.
        let uv = (in.uv - 0.5) * 2.0;
        let w = 0.63 - 0.21 * uv.y;
        let radius = length(vec2<f32>(uv.x / w, uv.y * 1.13));
        let uw_fade = select(1.0, exp(-length(view.world_position - p) * 0.14), view.world_position.y <= 0.0);
        let shade = (1.0 - smoothstep(0.18, 1.0, radius)) * daylight * uw_fade
            * (1.0 - smoothstep(13.0, 22.0, dist)) * smoothstep(0.05, 0.38, sub_depth);
        return vec4<f32>(0.009, 0.022, 0.018, shade * 0.48);
    }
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
    // Keep solid closed river boulders' outward normals intact (no inverted/hollow dark caps);
    // only flip double-sided thin blades/leaves/fins.
    if kind >= 0.5 && dot(N, V) < 0.0 {
        N = -N;
    }

    var albedo = vec3<f32>(0.25);
    var spec_boost = 0.0;
    var spec_pow = 36.0;
    var trans = 0.0;
    var wet_refl = 0.0;

    if kind < 0.5 {
        // Kind 0: Solid mossy wet riverbank & riffle boulders
        // Project rock grain in world metres so stretched boulders retain uniform texture scale.
        let abs_n = abs(N);
        let face = abs_n * abs_n;
        let weight = face / max(face.x + face.y + face.z, 0.001);
        let tex = textureSample(diffuse_tex, samp, p.zy * 0.58).rgb * weight.x
                + textureSample(diffuse_tex, samp, p.xz * 0.58).rgb * weight.y
                + textureSample(diffuse_tex, samp, p.xy * 0.58).rgb * weight.z;
        // Subtle camera-invariant Mikkelsen micro-relief for tactile carved rock without faceted shards
        let stone_luma = dot(tex, vec3<f32>(0.30, 0.55, 0.15));
        let micro_fade = (1.0 - smoothstep(10.0, 32.0, eye_dist)) * 0.20;
        let dpdx_p = dpdx(p);
        let dpdy_p = dpdy(p);
        let r1 = cross(dpdy_p, N);
        let r2 = cross(N, dpdx_p);
        let det = dot(dpdx_p, r1);
        let surf_grad = (r1 * dpdx(stone_luma) + r2 * dpdy(stone_luma)) / (abs(det) + 1e-4) * sign(det);
        N = normalize(N - clamp(surf_grad, vec3<f32>(-1.5), vec3<f32>(1.5)) * micro_fade);

        // Natural limestone/chalk river rock with solid lush moss caps on dry upward faces
        let stone_tint = mix(vec3<f32>(0.84, 0.83, 0.78), vec3<f32>(0.98, 0.94, 0.85), seed);
        let cap_up = smoothstep(0.32, 0.84, N.y + seed * 0.14 + (tex.g - 0.34) * 0.75);
        let dry_moss = smoothstep(0.06, 0.32, p.y) * cap_up;
        let moss_col = vec3<f32>(0.155, 0.230, 0.072) * (0.56 + 0.95 * tex.g);
        albedo = mix(tex * stone_tint, moss_col, dry_moss * 0.82);

        // Crisp wet darkening right at y ~= 0 (+0.22 m organic splash margin)
        let wet_line = 0.22 + 0.045 * sin(p.x * 3.1 + p.z * 2.7 + seed * 6.28);
        let wetness = 1.0 - smoothstep(wet_line - 0.14, wet_line + 0.07, p.y);
        let waterline_band = 1.0 - smoothstep(-0.04, 0.14, abs(p.y));
        albedo *= mix(1.0, 0.46, wetness) * mix(1.0, 0.84, waterline_band);
        let algae = smoothstep(-0.34, -0.02, p.y) * (1.0 - smoothstep(0.02, 0.16, p.y));
        albedo = mix(albedo, albedo * vec3<f32>(0.72, 0.88, 0.52), algae * 0.45);

        // Smooth wet-stone sheen (broad, non-faceted specular highlight + soft Fresnel sky gloss)
        let above_water = smoothstep(-0.04, 0.04, p.y);
        spec_boost = 0.32 * wetness * above_water * (1.0 - dry_moss * 0.65);
        spec_pow = 46.0;
        wet_refl = 0.16 * wetness * above_water * (1.0 - dry_moss * 0.55);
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
            let back = vec3<f32>(0.118, 0.116, 0.058);
            albedo = mix(belly, flank, smoothstep(0.16, 0.52, dorsal));
            albedo = mix(albedo, back, smoothstep(0.54, 0.88, dorsal));
            let spots = sin(along * 56.0 + dorsal * 5.0) * sin(dorsal * 31.0);
            let speckle = smoothstep(0.64, 0.87, spots) * smoothstep(0.50, 0.76, dorsal);
            let line = 1.0 - smoothstep(0.0, 0.055, abs(dorsal - 0.56));
            albedo *= 1.0 - 0.54 * speckle + 0.23 * line;
            let eye_r = length(vec2<f32>((along - 0.154) * 4.4, dorsal - 0.64));
            albedo = mix(albedo, vec3<f32>(0.010, 0.013, 0.008), 1.0 - smoothstep(0.060, 0.093, eye_r));
            spec_boost = 0.85 * (1.0 - smoothstep(0.68, 0.95, dorsal));
            spec_pow = 38.0;
        }
    }

    let fill = sky_irradiance(N, dusk) * mix(vec3<f32>(1.0), vec3<f32>(0.62, 0.74, 0.84), canopy.b);
    let ndl = max(dot(N, sun_dir), 0.0);
    let H = normalize(sun_dir + V);
    let ndh = max(dot(N, H), 0.0);
    let spec = pow(ndh, spec_pow) * spec_boost * csh * smoothstep(0.0, 0.18, ndl);
    var color = albedo * (fill + sun_col * csh * (ndl + trans)) + sun_col * spec;

    if wet_refl > 0.01 {
        let ndv_w = clamp(dot(V, N), 0.0, 1.0);
        let f_wet = 0.04 + 0.96 * pow(1.0 - ndv_w, 4.0);
        color = mix(color, fill * 1.40, wet_refl * f_wet);
    }

    color *= mix(vec3<f32>(0.105, 0.15, 0.24), vec3<f32>(1.0), daylight);
    let is_submerged = sub_depth > 0.0;
    if is_submerged {
        color = underwater(color, p, view.world_position, V, t, daylight, csh);
    }

    // Above-water Downs distance fog (smoothly fades out underwater across the ~0.33 m
    // waterline band so Jerlov absorption controls submerged visibility cleanly).
    let eye_sub = saturate(3.0 * (-view.world_position.y) + 0.5);
    let fog_weight = select(1.0, 1.0 - eye_sub, is_submerged);
    if fog_weight > 0.001 {
        let fog_day = vec3<f32>(0.54, 0.61, 0.70);
        var fog_col = mix(fog_day, vec3<f32>(0.84, 0.59, 0.42), dusk * 0.88);
        let sun_dot = max(dot(-V, sun_dir), 0.0);
        fog_col += vec3<f32>(1.0, 0.82, 0.56) * pow(sun_dot, 8.0) * (0.06 + 0.32 * dusk);
        let fog_d = max(eye_dist - 78.0, 0.0);
        let fog_t = 1.0 - exp(-fog_d * 0.00125 * 1.12);
        color = mix(color, fog_col, clamp(fog_t, 0.0, 0.94) * fog_weight);
    }

    return vec4<f32>(color, 1.0);
}
