// Sweeping distant highland & alpine mountain ranges (0.45 km - 6.8 km).
// Uses domain-warped ridged multifractal + glacial U-valley carving + geological cliff/heather/snow
// strata + 2-component RDR2/Death Stranding valley-mist & blue-violet Rayleigh aerial perspective!

#import "downs_sky.wgsl"::{cloud_plane, valley_air}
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

fn downs_river_center(z: f32) -> f32 {
    return 44.0 * sin(z * 0.0068 + 0.35) + 19.0 * sin(z * 0.0155 - 0.8);
}

fn downs_river_half_width(z: f32) -> f32 {
    return 14.0 + 4.2 * sin(z * 0.011 + 1.2);
}

fn downs_base_height(p: vec2<f32>) -> f32 {
    let warp = vec2<f32>(
        snoise(p * 0.0028 + vec2<f32>(3.1, 7.4)),
        snoise(p * 0.0028 + vec2<f32>(19.7, 11.2)),
    ) * 62.0;
    let q = p + warp;
    var h = 21.0 * snoise(q * 0.0036)
          + 8.5 * snoise(q * 0.0082 + vec2<f32>(7.3, -5.1))
          + 2.4 * snoise(q * 0.0165 + vec2<f32>(-4.1, 9.2));
    h = h + 13.5;

    let rx = downs_river_center(p.y);
    let rw = downs_river_half_width(p.y);
    let dx = abs(p.x - rx);
    let valley = smoothstep(rw * 1.15, rw + 88.0, dx);
    let channel = smoothstep(rw * 0.58, rw * 1.22, dx);
    let bed_depth = -2.2 - 0.65 * (1.0 - smoothstep(0.0, rw * 0.65, dx));
    let floodplain = 1.05 + 0.45 * snoise(p * 0.016 + vec2<f32>(2.4, -3.1));
    let upland = mix(floodplain, max(h, 2.2), valley * valley);
    var y = mix(bed_depth, upland, channel);

    let bench = smoothstep(rw * 1.35, rw * 2.0, dx) * (1.0 - smoothstep(1.6, 5.8, y));
    let puddle_n = snoise(p * 0.042 + vec2<f32>(31.4, -14.8));
    let puddle_dip = smoothstep(0.24, 0.72, puddle_n) * bench;
    y -= puddle_dip * 0.72;
    return y;
}

// Domain-warped ridged multifractal highland relief (0.0 everywhere inside 560 m valley).
fn mountain_relief(world_xz: vec2<f32>) -> f32 {
    let dist = length(world_xz);
    if dist <= 560.0 {
        return 0.0;
    }
    let dir = world_xz / dist;

    // Azimuthal massif envelope: dramatic peaks across the north/east/west horizon,
    // keeping a lower scenic river valley gap toward the south-southeast so it never feels like a bowl!
    let open_gap = smoothstep(-0.35, 0.85, dot(dir, normalize(vec2<f32>(0.35, 0.94))));
    let az_var = 0.55 + 0.55 * fbm2(dir * 2.4 + vec2<f32>(1.7, -2.3));
    let massif_env = mix(1.0, 0.32, open_gap) * az_var;

    // Layered sweeping foothills -> craggy escarpment -> alpine spine.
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

    return ridge * (foothills + escarpment + spine) * massif_env;
}

// Unified world-locked heightfield shared seamlessly by Mega Terrain, Highland Mountains, and Water reflections.
// Exact WGSL mirror of `coastal_shore_z` in `src/downs/mod.rs`.
fn coastal_shore_z(x: f32) -> f32 {
    let bay_dx = (x - 15.0) / 145.0;
    let cove_arc = 358.0 + 36.0 * smoothstep(0.0, 1.35, bay_dx * bay_dx);
    let wobble = 9.0 * sin(x * 0.017 + 0.6) + 4.5 * sin(x * 0.041 - 1.3);
    let outer = smoothstep(360.0, 1550.0, abs(x));
    let headland = 440.0 + 265.0*sin(x*0.0023) + 115.0*sin(x*0.0057+1.0) + 48.0*cos(x*0.011);
    return cove_arc + wobble + outer*headland;
}

// Exact WGSL mirror of `apply_coastal_shelf` in `src/downs/mod.rs`.
// Strictly identity for z <= 290.0 so inland terrain (z <= 280 m) is 100.0% untouched.
fn apply_coastal_shelf(p: vec2<f32>, base_h: f32) -> f32 {
    if p.y <= 290.0 {
        return base_h;
    }
    let shore_z = coastal_shore_z(p.x);
    let dz = p.y - shore_z;

    let blend_in = smoothstep(290.0, shore_z - 34.0, p.y);

    let back_d = max(-dz, 0.0);
    let sea_d = max(dz, 0.0);
    let beach_up = back_d * 0.052 + 0.00045 * back_d * back_d;
    let near_bed = max(-sea_d * 0.048 - 0.00018 * sea_d * sea_d, -12.0);
    let seabed = mix(near_bed, -12.0, smoothstep(75.0, 280.0, sea_d));
    var coast_y = select(seabed, beach_up, dz < 0.0);

    let bar_n = snoise(p * 0.028 + vec2<f32>(6.3, -4.1));
    let bar_mask = smoothstep(-32.0, -4.0, dz) * (1.0 - smoothstep(45.0, 140.0, dz));
    coast_y += bar_n * 0.22 * bar_mask;

    let rx = downs_river_center(p.y);
    let mouth_t = smoothstep(292.0, shore_z - 6.0, p.y);
    let estuary_w = downs_river_half_width(p.y) + 46.0 * mouth_t * mouth_t;
    let mouth_dx = abs(p.x - rx);
    let mouth_channel = (1.0 - smoothstep(estuary_w * 0.45, estuary_w * 1.15, mouth_dx))
        * (1.0 - smoothstep(-2.0, 26.0, dz));
    let mouth_bed = mix(
        -1.65 - 0.45 * (1.0 - smoothstep(0.0, estuary_w * 0.5, mouth_dx)),
        -0.45,
        smoothstep(-18.0, 6.0, dz),
    );
    coast_y = mix(coast_y, min(coast_y, mouth_bed), mouth_channel * 0.85);

    let west_rock = smoothstep(-32.0, -82.0, p.x) * (1.0 - smoothstep(-165.0, -230.0, p.x));
    let shelf_band = smoothstep(-24.0, -6.0, dz) * (1.0 - smoothstep(10.0, 28.0, dz));
    if west_rock > 0.001 && shelf_band > 0.001 {
        let pool_n = snoise(p * 0.13 + vec2<f32>(11.4, -7.8));
        let pool_dip = smoothstep(0.18, 0.72, pool_n);
        let rock_shelf = (0.38 - 0.56 * pool_dip) + 0.18 * snoise(p * 0.055 + vec2<f32>(-3.2, 5.1));
        coast_y = mix(coast_y, rock_shelf, west_rock * shelf_band * 0.72);
    }
    let west_bluff = west_rock * smoothstep(-8.0, -48.0, dz);
    coast_y += west_bluff * 4.2;

    return mix(base_h, coast_y, blend_in);
}

fn mountain_height(world_xz: vec2<f32>) -> f32 {
    if world_xz.y > 1600.0 || length(world_xz) >= 6200.0 { return -12.0; }
    if world_xz.y > 290.0 && world_xz.y >= coastal_shore_z(world_xz.x)-34.0 && length(world_xz) < 5200.0 { return apply_coastal_shelf(world_xz, 0.0); }
    let coast_height = apply_coastal_shelf(world_xz, inland_height(world_xz));
    let edge_distance = length(world_xz) + 103.0*sin(world_xz.x*0.003+world_xz.y*0.002) + 43.0*cos(world_xz.y*0.009-world_xz.x*0.005);
    return mix(coast_height, -12.0, smoothstep(5450.0, 6050.0, edge_distance));
}

fn inland_height(world_xz: vec2<f32>) -> f32 {
    let dist = length(world_xz);
    let relief = mountain_relief(world_xz);
    if dist >= 1500.0 {
        return 4.0 + relief;
    }
    let base = downs_base_height(world_xz);
    let downs_fade = 1.0 - smoothstep(650.0, 1500.0, dist);
    return mix(4.0, base, downs_fade) + relief;
}

fn mountain_normal(p: vec2<f32>, eps: f32) -> vec3<f32> {
    let hl = mountain_height(p - vec2<f32>(eps, 0.0));
    let hr = mountain_height(p + vec2<f32>(eps, 0.0));
    let hd = mountain_height(p - vec2<f32>(0.0, eps));
    let hu = mountain_height(p + vec2<f32>(0.0, eps));
    return normalize(vec3<f32>(hl - hr, 2.0 * eps, hd - hu));
}

// Organic wild island foothills & alpine granite slopes (520 m - 6.8 km):
// replaces artificial rectangular farmland with wild rolling grassland, scattered foothills forest,
// exposed granite crags & scree, and alpine snow ridges.

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    // Vertex encodes (angle in [0..TAU], radial_t in [0..1], 0.0)
    let ang = v.position.x;
    let rt = v.position.y;
    // Exponential radial ring from 640 m out to 6,816 m anchored around camera XZ.
    // Overlaps Mega Terrain cleanly across 640..760 m and meets exact height at 700 m.
    let radius = 640.0 * pow(10.65, rt);
    let world_xz = focus.xz + vec2<f32>(cos(ang), sin(ang)) * radius;
    let base_y = mountain_height(world_xz);
    let world_pos = vec3<f32>(world_xz.x, base_y, world_xz.y);

    var out: VertexOutput;
    out.world_position = vec4<f32>(world_pos, 1.0);
    out.position = position_world_to_clip(world_pos);
    out.world_normal = mountain_normal(world_xz, max(2.2, radius * 0.011));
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

    // Fast vertex normal + crisp analytical ridged-crag normal perturbation (scaled gently on low valley slopes).
    let r_pos = p.xz * 0.0042;
    let r0 = 1.0 - abs(snoise(r_pos));
    let rx = 1.0 - abs(snoise(r_pos + vec2<f32>(0.08, 0.0)));
    let rz = 1.0 - abs(snoise(r_pos + vec2<f32>(0.0, 0.08)));
    let detail = fbm2(p.xz * 0.0085 + vec2<f32>(p.y * 0.004, -p.y * 0.003));
    let crag_weight = 0.25 + 0.75 * smoothstep(28.0, 110.0, p.y);
    let crag_n = vec3<f32>((r0 - rx) * 4.5 + detail * 0.22, 0.0, (r0 - rz) * 4.5 - detail * 0.22) * crag_weight;
    var N = normalize(in.world_normal + crag_n);
    let slope = 1.0 - clamp(N.y, 0.0, 1.0);

    // Sculpted wild island strata: lush wild grassland -> foothills woodland -> weathered granite crags -> snow peaks.
    let strata = sin(p.y * 0.065 + detail * 4.2) * 0.5 + 0.5;
    let moor = mix(vec3<f32>(0.052, 0.098, 0.034), vec3<f32>(0.104, 0.116, 0.046), smoothstep(-0.35, 0.55, detail));
    let granite = mix(vec3<f32>(0.078, 0.086, 0.102), vec3<f32>(0.235, 0.232, 0.236), strata) * (0.68 + 0.52 * r0);
    var albedo = mix(moor, granite, smoothstep(0.14, 0.34, slope + detail * 0.13));

    // Organic wild foothills forest & grassland sweeps (zero rectangular farmland or hedgerow fences).
    let foothill_alt = 1.0 - smoothstep(115.0, 215.0, p.y - detail * 30.0);
    let foothill_dist = 1.0 - smoothstep(2400.0, 4000.0, dist);
    let foothill_biome = foothill_alt * foothill_dist * (1.0 - smoothstep(0.16, 0.31, slope));
    if foothill_biome > 0.01 {
        let grass_macro = 0.5 + 0.5 * fbm2(p.xz * 0.0024 + vec2<f32>(3.4, -7.2));
        let grass_col = mix(vec3<f32>(0.064, 0.118, 0.038), vec3<f32>(0.118, 0.156, 0.052), grass_macro);
        // Dense dark conifer/broadleaf forest belts hugging the mountain foothills & moist gullies
        let forest_band = smoothstep(0.10, 0.46, snoise(p.xz * 0.0036 + vec2<f32>(6.8, -3.5)) + 0.28 * detail + 0.22 * smoothstep(20.0, 95.0, p.y));
        let forest_col = mix(vec3<f32>(0.022, 0.048, 0.020), vec3<f32>(0.046, 0.082, 0.030), 0.5 + 0.5 * snoise(p.xz * 0.048));
        let wild_col = mix(grass_col, forest_col, forest_band * 0.80);
        albedo = mix(albedo, wild_col, foothill_biome * 0.85);
    }

    // Exposed weathered granite scree & rocky ledges on steeper foothills.
    let scree = smoothstep(0.12, 0.26, slope + 0.04 * detail) * foothill_alt * foothill_dist;
    albedo = mix(albedo, granite * 1.06, scree * 0.62);

    // Crisp alpine snow clinging to high granite ridges & sheltered gullies above 240 m.
    let snow_alt = smoothstep(235.0, 420.0, p.y + detail * 95.0 - slope * 155.0);
    albedo = mix(albedo, vec3<f32>(0.84, 0.87, 0.92), snow_alt * 0.90);

    let overcast = weather_info.z;

    // Cloud shadows sweeping across distant highland faces!
    let cd = textureSampleLevel(clouds_tex, linear_sampler, cloud_plane(p, sun_dir) - sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.38 * day * smoothstep(0.84 - sky_state.z, 1.12 - sky_state.z, cd);

    // Blend lighting smoothly across the 700..1650 m join with Mega Terrain for an invisible handoff.
    let near_join = 1.0 - smoothstep(700.0, 1650.0, dist);
    let day_sun = mix(vec3<f32>(1.85, 1.62, 1.30), vec3<f32>(1.65, 1.48, 1.24), near_join);
    let dusk_sun = mix(vec3<f32>(2.15, 0.92, 0.36), vec3<f32>(2.10, 0.96, 0.42), near_join);
    let sun_col = mix(vec3<f32>(0.26, 0.36, 0.56), mix(day_sun, dusk_sun, dusk), day);
    let day_ir = vec3<f32>(0.209424, 0.260891, 0.367083)
        + vec3<f32>(0.067170, 0.088842, 0.120590) * N.x
        + vec3<f32>(0.211683, 0.262582, 0.372720) * N.y
        + vec3<f32>(-0.059156, -0.080388, -0.113399) * N.z;
    let dusk_ir = vec3<f32>(0.309567, 0.311636, 0.320766)
        + vec3<f32>(0.064866, 0.052850, 0.036904) * N.x
        + vec3<f32>(0.255104, 0.272551, 0.301435) * N.y
        + vec3<f32>(-0.126480, -0.096465, -0.059008) * N.z;
    let night_amb = vec3<f32>(0.052, 0.078, 0.132) * (0.65 + 0.35 * max(N.y, 0.0));
    let amb_scale = mix(0.72, 0.94, near_join);
    let ambient = mix(night_amb, max(mix(day_ir, dusk_ir, dusk), vec3<f32>(0.02)) * amb_scale, day);
    let ndl = max(dot(N, sun_dir), 0.0);
    var col = albedo * (ambient + sun_col * csh * ndl);

    let path = dist + 7200.0 * smoothstep(5400.0, 6750.0, dist);
    return vec4<f32>(valley_air(col, view.world_position, ray_dir, path, in.position.xy,
        lighting, sky_state.xyz, clouds_tex, linear_sampler, clouds_tex, false), 1.0);
}
