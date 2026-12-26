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
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var<uniform> weather_info: vec4<f32>; // x=wetness, y=rain, z=overcast, w=twilight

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

struct FoothillPatch {
    albedo: vec3<f32>,
    hedge: f32,
    edge_dir: vec2<f32>,
    hedge_shadow: f32,
}

// Lower-foothill Bohemian/English countryside closes (520 m - 3.2 km, below 185 m elevation):
// gentle pasture vs golden hay parcels, faint chalky borders, dark bushy hedgerows & hillside woodlots.
fn eval_foothill_patchwork(xz: vec2<f32>, sun_xz: vec2<f32>, arable: f32) -> FoothillPatch {
    let rot = vec2<f32>(xz.x * 0.85 - xz.y * 0.52, xz.x * 0.52 + xz.y * 0.85);
    let warp = vec2<f32>(
        snoise(xz * 0.0022 + vec2<f32>(4.7, -9.1)),
        snoise(xz * 0.0022 + vec2<f32>(-13.2, 6.4)),
    ) * 52.0;
    let wp = rot + warp;
    // Slightly broader hillside closes (~175 m) so patchwork & hedges read cleanly at 0.6-2.5 km.
    let gp = wp * vec2<f32>(0.0056, 0.0042);
    let cell = floor(gp);
    let frac_p = fract(gp);

    var d1 = 8.0;
    var d2 = 8.0;
    var v1 = vec2<f32>(0.0);
    var v2 = vec2<f32>(0.0);
    var id1 = vec2<f32>(0.0);
    var id2 = vec2<f32>(0.0);

    for (var j: i32 = -1; j <= 1; j = j + 1) {
        for (var i: i32 = -1; i <= 1; i = i + 1) {
            let nb = vec2<f32>(f32(i), f32(j));
            let c = cell + nb;
            let jitter = vec2<f32>(hash21(c + vec2<f32>(1.7, 9.2)), hash21(c + vec2<f32>(8.3, 2.8)));
            let diff = nb + (0.16 + 0.68 * jitter) - frac_p;
            let d = dot(diff, diff);
            if d < d1 {
                d2 = d1;
                v2 = v1;
                id2 = id1;
                d1 = d;
                v1 = diff;
                id1 = c;
            } else if d < d2 {
                d2 = d;
                v2 = diff;
                id2 = c;
            }
        }
    }

    let delta = v2 - v1;
    let edge_n = delta / max(length(delta), 0.001);
    let edge_d = dot(0.5 * (v1 + v2), edge_n);
    let edge_world = normalize(vec2<f32>(edge_n.x * 0.85 + edge_n.y * 0.52, -edge_n.x * 0.52 + edge_n.y * 0.85));

    let cid = hash21(id1 + vec2<f32>(5.1, 13.7));
    let cid2 = hash21(id1 + vec2<f32>(19.4, 3.3));
    let e_pair = min(id1, id2) * 1.13 + max(id1, id2) * 2.41;
    let edge_id = hash21(e_pair + vec2<f32>(7.7, -4.3));

    let ang = cid2 * 3.14159;
    let strip_dir = vec2<f32>(cos(ang), sin(ang));
    let furrow = 0.5 + 0.5 * sin(dot(wp, strip_dir) * 0.22);
    let tone_var = 0.88 + 0.24 * snoise(xz * 0.007 + vec2<f32>(-2.1, 5.4));

    var col: vec3<f32>;
    if cid < 0.28 {
        // Grazed green pasture
        col = mix(vec3<f32>(0.068, 0.114, 0.038), vec3<f32>(0.095, 0.138, 0.048), furrow * 0.5);
    } else if cid < 0.50 {
        // Warm upland meadow
        col = mix(vec3<f32>(0.118, 0.152, 0.054), vec3<f32>(0.155, 0.178, 0.066), furrow * 0.6);
    } else if cid < 0.72 {
        // Golden hay / wheat close
        col = mix(vec3<f32>(0.205, 0.178, 0.078), vec3<f32>(0.258, 0.214, 0.095), furrow * 0.75);
    } else if cid < 0.84 {
        // Dry stubble / pale arable
        col = mix(vec3<f32>(0.225, 0.194, 0.105), vec3<f32>(0.268, 0.228, 0.122), furrow * 0.65);
    } else {
        // Hillside woodlot copse (dark oak/birch stand clinging to lower slopes)
        let canopy_n = 0.5 + 0.5 * snoise(xz * 0.055);
        col = mix(vec3<f32>(0.026, 0.052, 0.020), vec3<f32>(0.058, 0.088, 0.030), canopy_n);
    }
    col *= tone_var;

    // Faint chalky headland / farm lane along select field edges.
    let track_band = 1.0 - smoothstep(0.012, 0.046, abs(edge_d - 0.032));
    let track_gate = smoothstep(0.42, 0.52, edge_id) * (1.0 - smoothstep(0.84, 0.92, edge_id));
    col = mix(col, vec3<f32>(0.22, 0.198, 0.145) * tone_var, track_band * track_gate * arable * 0.45);

    // Dark bushy hedgerow bands framing distant hillside fields.
    let bush_n = snoise(xz * 0.046 + vec2<f32>(3.1, -5.7));
    let hedge_w = 0.034 + 0.014 * bush_n;
    let hedge_gate = (1.0 - smoothstep(0.72, 0.80, edge_id)) * smoothstep(-0.62, -0.22, bush_n);
    let hedge_t = (1.0 - smoothstep(hedge_w * 0.42, hedge_w * 1.15, edge_d)) * hedge_gate * arable;
    let hedge_col = mix(vec3<f32>(0.018, 0.036, 0.014), vec3<f32>(0.044, 0.072, 0.025), 0.5 + 0.5 * bush_n);
    col = mix(col, hedge_col, hedge_t * 0.94);

    let lee = clamp(dot(edge_world, sun_xz), 0.0, 1.0);
    let shadow_strip = (1.0 - smoothstep(hedge_w * 0.65, hedge_w * 2.3, edge_d)) * (1.0 - hedge_t) * hedge_gate * arable;
    let hedge_shadow = 1.0 - 0.38 * shadow_strip * lee;

    var res: FoothillPatch;
    res.albedo = col;
    res.hedge = hedge_t;
    res.edge_dir = edge_world;
    res.hedge_shadow = hedge_shadow;
    return res;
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
    var N = normalize(in.world_normal + crag_n);
    let slope = 1.0 - clamp(N.y, 0.0, 1.0);

    // Sculpted highland geological strata (countryside foothills -> heather moor -> granite crags -> snow ridges).
    let strata = sin(p.y * 0.065 + detail * 4.2) * 0.5 + 0.5;
    let moor = mix(vec3<f32>(0.044, 0.082, 0.029), vec3<f32>(0.105, 0.088, 0.046), smoothstep(-0.3, 0.5, detail));
    let rock = mix(vec3<f32>(0.068, 0.080, 0.104), vec3<f32>(0.215, 0.215, 0.225), strata) * (0.65 + 0.55 * r0);
    var albedo = mix(moor, rock, smoothstep(0.15, 0.37, slope + detail * 0.14));

    // KCD2-style lower foothill countryside patchwork, dark bushy hedgerows, scattered woodlots & dry chalk banks.
    var hedge_shadow = 1.0;
    let foothill_alt = 1.0 - smoothstep(105.0, 195.0, p.y - detail * 28.0);
    let foothill_dist = 1.0 - smoothstep(2200.0, 3600.0, dist);
    let foothill_arable = foothill_alt * foothill_dist * (1.0 - smoothstep(0.15, 0.29, slope));
    if foothill_arable > 0.01 {
        let sun_xz = normalize(sun_dir.xz + vec2<f32>(0.0001));
        let fp = eval_foothill_patchwork(p.xz, sun_xz, foothill_arable);
        // Scattered organic hillside woodlot clumps that break up open pasture organically.
        let woodlot = smoothstep(0.24, 0.54, snoise(p.xz * 0.0042 + vec2<f32>(6.8, -3.5)) + 0.22 * detail) * foothill_alt;
        let copse_col = mix(vec3<f32>(0.025, 0.048, 0.019), vec3<f32>(0.052, 0.082, 0.029), 0.5 + 0.5 * snoise(p.xz * 0.05));
        let country_col = mix(fp.albedo, copse_col, woodlot * 0.72);
        albedo = mix(albedo, country_col, foothill_arable * 0.86);
        N = normalize(N + vec3<f32>(fp.edge_dir.x, 0.0, fp.edge_dir.y) * (fp.hedge * foothill_arable * 0.35));
        hedge_shadow = mix(1.0, fp.hedge_shadow, foothill_arable);
    }

    // Exposed dry chalky/earth banks on steeper lower-hill slopes (transitions naturally into highland crags above).
    let dry_bank = smoothstep(0.12, 0.26, slope + 0.04 * detail) * foothill_alt * foothill_dist;
    let dry_col = mix(vec3<f32>(0.19, 0.165, 0.118), vec3<f32>(0.295, 0.268, 0.205), strata) * (0.78 + 0.38 * r0);
    albedo = mix(albedo, dry_col, dry_bank * 0.52);

    // Crisp alpine snow clinging to high ridges & sheltered gullies above 240 m.
    let snow_alt = smoothstep(235.0, 420.0, p.y + detail * 95.0 - slope * 155.0);
    albedo = mix(albedo, vec3<f32>(0.84, 0.87, 0.92), snow_alt * 0.90);

    let overcast = weather_info.z;
    let twilight = weather_info.w;

    // Cloud shadows sweeping across distant highland faces!
    let cd = textureSampleLevel(clouds_tex, linear_sampler, p.xz / 920.0 - sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.38 * day * smoothstep(0.84 - sky_state.z, 1.12 - sky_state.z, cd);

    let sun_col = mix(vec3<f32>(0.26, 0.36, 0.56), mix(vec3<f32>(1.85, 1.62, 1.30), vec3<f32>(2.15, 0.92, 0.36), dusk), day);
    let day_ir = vec3<f32>(0.209424, 0.260891, 0.367083)
        + vec3<f32>(0.067170, 0.088842, 0.120590) * N.x
        + vec3<f32>(0.211683, 0.262582, 0.372720) * N.y
        + vec3<f32>(-0.059156, -0.080388, -0.113399) * N.z;
    let dusk_ir = vec3<f32>(0.309567, 0.311636, 0.320766)
        + vec3<f32>(0.064866, 0.052850, 0.036904) * N.x
        + vec3<f32>(0.255104, 0.272551, 0.301435) * N.y
        + vec3<f32>(-0.126480, -0.096465, -0.059008) * N.z;
    let night_amb = vec3<f32>(0.052, 0.078, 0.132) * (0.65 + 0.35 * max(N.y, 0.0));
    let ambient = mix(night_amb, max(mix(day_ir, dusk_ir, dusk), vec3<f32>(0.02)) * 0.72, day);
    let ndl = max(dot(N, sun_dir), 0.0);
    var col = albedo * (ambient + sun_col * csh * hedge_shadow * ndl);

    // Crisp 2-Component RDR2 / Death Stranding Aerial Perspective matched to baked HDRI / night horizon!
    let avg_y = max(0.5 * (view.world_position.y + p.y) - 10.0, 0.0);
    let mist_density = (0.00020 + 0.00018 * overcast) * exp(-avg_y * 0.0095);
    let mist_t = 1.0 - exp(-dist * mist_density);
    let rayleigh_ext = 1.0 - exp(-dist * vec3<f32>(0.00010, 0.00014, 0.00021));

    let sun_dot = max(dot(ray_dir, sun_dir), 0.0);
    let day_base = mix(vec3<f32>(0.54, 0.61, 0.70), vec3<f32>(0.46, 0.50, 0.55), overcast);
    var night_base = mix(vec3<f32>(0.032, 0.052, 0.095), vec3<f32>(0.028, 0.042, 0.072), overcast);
    night_base = mix(night_base, vec3<f32>(0.16, 0.11, 0.19), twilight * 0.55);
    var cool_haze = mix(night_base, day_base, day);
    cool_haze = mix(cool_haze, vec3<f32>(0.84, 0.59, 0.42), dusk * (0.88 - 0.22 * overcast));
    let warm_glow = mix(vec3<f32>(0.96, 0.86, 0.68), vec3<f32>(1.15, 0.72, 0.40), dusk);
    let haze_col = mix(cool_haze, warm_glow, pow(sun_dot, 6.0) * (0.35 + 0.45 * dusk) * day * (1.0 - 0.70 * overcast));

    col = mix(col, haze_col, clamp(rayleigh_ext, vec3<f32>(0.0), vec3<f32>(0.94)));
    col = mix(col, haze_col * mix(1.02, 1.06, day), clamp(mist_t * 0.88, 0.0, 0.92));

    // Blend bottom skirt smoothly into horizon haze so no hard cutoff ever appears.
    let far_fade = smoothstep(5400.0, 6750.0, dist);
    col = mix(col, haze_col, far_fade * 0.85);
    return vec4<f32>(col, 1.0);
}
