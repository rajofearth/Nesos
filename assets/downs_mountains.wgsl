// Sweeping distant highland & alpine mountain ranges (0.45 km - 6.8 km).
// Uses domain-warped ridged multifractal + glacial U-valley carving + geological cliff/heather/snow
// strata + 2-component RDR2/Death Stranding valley-mist & blue-violet Rayleigh aerial perspective!

#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky_state: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> focus: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var clouds_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var linear_sampler: sampler;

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

fn fbm2(p: vec2<f32>) -> f32 {
    return 0.65 * snoise(p) + 0.35 * snoise(p * 2.07 + vec2<f32>(7.1, -3.4));
}

// Domain-warped ridged multifractal with glacial U-valley carving (RDR2 / Death Stranding mountains).
fn mountain_height(world_xz: vec2<f32>) -> f32 {
    let dist = length(world_xz);
    let dir = world_xz / max(dist, 1.0);

    // Azimuthal massif envelope: dramatic peaks across the north/east/west horizon,
    // keeping a lower scenic river valley gap toward the south-southeast so it never feels like a bowl!
    let open_gap = smoothstep(-0.35, 0.85, dot(dir, normalize(vec2<f32>(0.35, 0.94))));
    let az_var = 0.55 + 0.55 * fbm2(dir * 2.4 + vec2<f32>(1.7, -2.3));
    let massif_env = mix(1.0, 0.32, open_gap) * az_var;

    // Deliberate valley air-gap trough around 480-950 m, then layered sweeping foothills -> craggy alpine ranges!
    let foothills = smoothstep(560.0, 1450.0, dist) * 155.0;
    let escarpment = smoothstep(1150.0, 3000.0, dist) * 460.0;
    let spine = smoothstep(2500.0, 5600.0, dist) * 560.0;

    let p_in = world_xz * 0.00078;
    let strike = mat2x2<f32>(vec2<f32>(0.82, -0.57), vec2<f32>(0.57, 0.82));
    var p = strike * p_in * vec2<f32>(0.78, 1.32);
    p += vec2<f32>(fbm2(p * 0.52), fbm2(p * 0.52 + vec2<f32>(5.2, 1.3))) * 0.46;

    var sum = 0.0;
    var amp = 0.52;
    var freq = 1.0;
    var weight = 1.0;
    for (var i: i32 = 0; i < 5; i = i + 1) {
        var n = 1.0 - abs(snoise(p * freq));
        n = n * n * weight;
        weight = clamp(n * 1.95, 0.0, 1.0);
        sum += n * amp;
        freq *= 2.08;
        amp *= 0.48;
    }

    // Broad glacial U-valleys / passes carved between overlapping peaks.
    let v = abs(snoise(p_in * 0.72 + vec2<f32>(11.3, -4.7)));
    let carve = exp(-v * 4.2) * 0.38;
    let ridge = max(sum - carve, 0.0);

    let base_drop = mix(-28.0, -8.0, smoothstep(500.0, 1200.0, dist));
    return base_drop + ridge * (foothills + escarpment + spine) * massif_env;
}

fn mountain_normal(p: vec2<f32>, eps: f32) -> vec3<f32> {
    let hl = mountain_height(p - vec2<f32>(eps, 0.0));
    let hr = mountain_height(p + vec2<f32>(eps, 0.0));
    let hd = mountain_height(p - vec2<f32>(0.0, eps));
    let hu = mountain_height(p + vec2<f32>(0.0, eps));
    return normalize(vec3<f32>(hl - hr, 2.0 * eps, hd - hu));
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    // Vertex encodes (angle in [0..TAU], radial_t in [0..1], 0.0)
    let ang = v.position.x;
    let rt = v.position.y;
    // Exponential radial ring from 520 m out to 6,800 m (anchored around camera XZ so mountains surround the world).
    let radius = 520.0 * pow(13.2, rt);
    let world_xz = focus.xz + vec2<f32>(cos(ang), sin(ang)) * radius;
    let y = mountain_height(world_xz);
    let world_pos = vec3<f32>(world_xz.x, y, world_xz.y);

    var out: VertexOutput;
    out.world_position = vec4<f32>(world_pos, 1.0);
    out.position = position_world_to_clip(world_pos);
    out.world_normal = mountain_normal(world_xz, radius * 0.012);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let to_frag = p - view.world_position;
    let dist = length(to_frag);
    let ray_dir = to_frag / max(dist, 1.0);

    let sun_dir = normalize(lighting.xyz);
    let day = clamp(lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, lighting.y)) * day;

    // Fast vertex normal + crisp analytical ridged-crag normal perturbation (only 4 snoise/px -> huge FPS + sculpted rock!).
    let r_pos = p.xz * 0.0042;
    let r0 = 1.0 - abs(snoise(r_pos));
    let rx = 1.0 - abs(snoise(r_pos + vec2<f32>(0.08, 0.0)));
    let rz = 1.0 - abs(snoise(r_pos + vec2<f32>(0.0, 0.08)));
    let detail = fbm2(p.xz * 0.0085 + vec2<f32>(p.y * 0.004, -p.y * 0.003));
    let crag_n = vec3<f32>((r0 - rx) * 4.5 + detail * 0.22, 0.0, (r0 - rz) * 4.5 - detail * 0.22);
    let N = normalize(in.world_normal + crag_n);
    let slope = 1.0 - clamp(N.y, 0.0, 1.0);

    // Sculpted highland geological strata (rich heather foothills -> crisp granite crags -> snow ridges & gullies).
    let strata = sin(p.y * 0.065 + detail * 4.2) * 0.5 + 0.5;
    let moor = mix(vec3<f32>(0.036, 0.075, 0.026), vec3<f32>(0.092, 0.074, 0.038), smoothstep(-0.3, 0.5, detail));
    let rock = mix(vec3<f32>(0.065, 0.078, 0.105), vec3<f32>(0.21, 0.215, 0.23), strata) * (0.65 + 0.55 * r0);
    var albedo = mix(moor, rock, smoothstep(0.14, 0.36, slope + detail * 0.14));

    // Crisp alpine snow clinging to high ridges & sheltered gullies above 240 m.
    let snow_alt = smoothstep(235.0, 420.0, p.y + detail * 95.0 - slope * 155.0);
    albedo = mix(albedo, vec3<f32>(0.84, 0.87, 0.92), snow_alt * 0.90);

    // Cloud shadows sweeping across distant highland faces!
    let cd = textureSampleLevel(clouds_tex, linear_sampler, p.xz / 920.0 - sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.38 * day * smoothstep(0.84 - sky_state.z, 1.12 - sky_state.z, cd);

    let sun_col = mix(vec3<f32>(0.16, 0.22, 0.38), mix(vec3<f32>(1.85, 1.62, 1.30), vec3<f32>(2.15, 0.92, 0.36), dusk), day);
    let day_ir = vec3<f32>(0.209424, 0.260891, 0.367083)
        + vec3<f32>(0.067170, 0.088842, 0.120590) * N.x
        + vec3<f32>(0.211683, 0.262582, 0.372720) * N.y
        + vec3<f32>(-0.059156, -0.080388, -0.113399) * N.z;
    let dusk_ir = vec3<f32>(0.309567, 0.311636, 0.320766)
        + vec3<f32>(0.064866, 0.052850, 0.036904) * N.x
        + vec3<f32>(0.255104, 0.272551, 0.301435) * N.y
        + vec3<f32>(-0.126480, -0.096465, -0.059008) * N.z;
    let ambient = mix(vec3<f32>(0.02, 0.03, 0.06), max(mix(day_ir, dusk_ir, dusk), vec3<f32>(0.02)) * 0.72, day);
    let ndl = max(dot(N, sun_dir), 0.0);
    var col = albedo * (ambient + sun_col * csh * ndl);

    // Crisp 2-Component RDR2 / Death Stranding Aerial Perspective matched to baked HDRI horizon!
    let avg_y = max(0.5 * (view.world_position.y + p.y) - 10.0, 0.0);
    let mist_density = 0.00020 * exp(-avg_y * 0.0095);
    let mist_t = 1.0 - exp(-dist * mist_density);
    let rayleigh_ext = 1.0 - exp(-dist * vec3<f32>(0.00010, 0.00014, 0.00021));

    let sun_dot = max(dot(ray_dir, sun_dir), 0.0);
    let cool_haze = mix(vec3<f32>(0.54, 0.61, 0.70), vec3<f32>(0.84, 0.59, 0.42), dusk * 0.88);
    let warm_glow = mix(vec3<f32>(0.96, 0.86, 0.68), vec3<f32>(1.15, 0.72, 0.40), dusk);
    let haze_col = mix(cool_haze, warm_glow, pow(sun_dot, 6.0) * (0.35 + 0.45 * dusk));

    col = mix(col, haze_col, clamp(rayleigh_ext, vec3<f32>(0.0), vec3<f32>(0.94)));
    col = mix(col, haze_col * 1.06, clamp(mist_t * 0.88, 0.0, 0.92));

    // Blend bottom skirt smoothly into horizon haze so no hard cutoff ever appears.
    let far_fade = smoothstep(5400.0, 6750.0, dist);
    col = mix(col, haze_col, far_fade * 0.85);
    return vec4<f32>(col, 1.0);
}
