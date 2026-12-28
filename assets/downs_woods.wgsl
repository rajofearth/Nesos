#import "downs_grass.wgsl"::local_wind_gust
#import "downs_sky.wgsl"::{cloud_plane, valley_air}
#import bevy_pbr::{forward_io::Vertex,mesh_functions,mesh_view_bindings::{view,globals},view_transformations::position_world_to_clip}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> sun: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var atlas: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var samp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var clouds: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var wood: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var birch_wood: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var alder_wood: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var maple_wood: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var pine_wood: texture_2d<f32>;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) p: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) data: vec4<f32>,
    @location(3) axis: vec3<f32>,
    @location(4) next_view: vec4<f32>,
    @location(5) local_p: vec3<f32>,
}

#ifdef WEB_PERF
const CLOSE_NEAR: f32 = 10.0;
const CLOSE_FAR: f32 = 16.0;
#else
const CLOSE_NEAR: f32 = 26.0;
const CLOSE_FAR: f32 = 34.0;
#endif

// Four azimuths per row pair (3 oaks + Silver Birch + Alder + Woodland Maple + Highland Spruce = 14 rows).
// Views on the reverse side share mirrored captures.
fn tile(sector: f32, kind: f32, uv: vec2<f32>) -> vec2<f32> {
    let index = sector - 4. * floor(sector / 4.);
    let flip = fract(sector / 8.) >= 0.5;
    let coord = vec2(select(uv.x, 1. - uv.x, flip), uv.y);
    return (coord + vec2(index % 2., floor(index / 2.) + kind * 2.)) / vec2(2., 14.);
}

fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3(0.1031, 0.11369, 0.13787));
    q += dot(q, q.yzx + 19.19);
    return fract((q.x + q.y) * q.z);
}

fn vnoise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3. - 2. * f);
    let n000 = hash31(i + vec3(0., 0., 0.));
    let n100 = hash31(i + vec3(1., 0., 0.));
    let n010 = hash31(i + vec3(0., 1., 0.));
    let n110 = hash31(i + vec3(1., 1., 0.));
    let n001 = hash31(i + vec3(0., 0., 1.));
    let n101 = hash31(i + vec3(1., 0., 1.));
    let n011 = hash31(i + vec3(0., 1., 1.));
    let n111 = hash31(i + vec3(1., 1., 1.));
    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);
    return mix(mix(nx00, nx10, u.y), mix(nx01, nx11, u.y), u.z);
}

fn lum_of(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.299, 0.587, 0.114));
}

// Multi-tap finite-difference / Sobel height-to-normal & furrow cavity helper for any bark texture.
// Returns vec4(dh_du, dh_dv, cavity_dip, h_center).
fn bark_relief(tex: texture_2d<f32>, uv: vec2<f32>, step_uv: vec2<f32>, h_c: f32) -> vec4<f32> {
    let hl = lum_of(textureSampleLevel(tex, samp, fract(uv - vec2(step_uv.x, 0.)), 0.).rgb);
    let hr = lum_of(textureSampleLevel(tex, samp, fract(uv + vec2(step_uv.x, 0.)), 0.).rgb);
    let hd = lum_of(textureSampleLevel(tex, samp, fract(uv - vec2(0., step_uv.y)), 0.).rgb);
    let hu = lum_of(textureSampleLevel(tex, samp, fract(uv + vec2(0., step_uv.y)), 0.).rgb);
    let h_avg = 0.25 * (hl + hr + hd + hu);
    return vec4(hr - hl, hu - hd, h_c - h_avg, h_c);
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out;
    let m = mesh_functions::get_world_from_local(v.instance_index);
    let close = v.color.w > 0.5;
    let kind = select(-v.color.w, v.color.w - 1., close);
    let root = select(v.position, m[3].xyz, close);
    let to_eye = view.world_position.xz - root.xz;
    let dist = length(to_eye);
    var local = v.position;
    var v_nrm = v.normal;
    let seed = fract(dot(root.xz, vec2(.167, .351)));
    let is_birch = kind > 2.5 && kind < 3.5;
    let is_alder = kind > 3.5 && kind < 4.5;
    let is_maple = kind > 4.5 && kind < 5.5;
    let is_pine = kind > 5.5;

    // 1. Flared 5-6 lobe buttress roots gripping the earth on close 3D trunks (local.y < 1.25 m).
    if close && v.color.y < 0.5 && local.y < 1.25 {
        let r_xz = length(local.xz);
        // Protect low spreading boughs (e.g. spreading oak) while flaring all trunk bases cleanly.
        let trunk_core = 1. - smoothstep(0.42, 0.78, r_xz);
        if trunk_core > 0.001 && r_xz > 0.004 {
            let fh = 1. - smoothstep(-0.08, 1.25, local.y);
            let flare_curve = fh * fh * (0.42 + 0.58 * fh);
            let lobes = select(5.0, 6.0, seed > 0.48);
            let theta = atan2(local.z, local.x);
            let th = theta + seed * 6.283185 + local.y * (seed - 0.5) * 0.85;
            let lobe_wave = 0.52 + 0.48 * cos(th * lobes) + 0.16 * cos(th * (lobes - 2.0) + seed * 11.3);
            let dlobe_dth = -0.48 * lobes * sin(th * lobes) - 0.16 * (lobes - 2.0) * sin(th * (lobes - 2.0) + seed * 11.3);
            // Oaks/alders/maples flare boldly; pine already has a baked collar so add organic variation; birch stays graceful.
            let sp_flare = select(
                select(select(select(1.08, 0.62, is_birch), 0.96, is_alder), 0.92, is_maple),
                0.72,
                is_pine
            );
            let amp = (0.095 + 0.34 * r_xz) * flare_curve * trunk_core * sp_flare;
            let rad_push = amp * max(lobe_wave, 0.12);
            let rad_dir = local.xz / r_xz;
            local.x += rad_dir.x * rad_push;
            local.z += rad_dir.y * rad_push;
            // Root toes dip gently into the turf so trunks anchor solidly on sloped ground.
            local.y -= max(lobe_wave - 0.34, 0.0) * flare_curve * trunk_core * sp_flare * 0.055;
            // Sculpt buttress ridge flank & upward-facing root-top normals analytically.
            let tan_dir = vec3(-rad_dir.y, 0.0, rad_dir.x);
            let fl_slope = clamp(amp * dlobe_dth / max(r_xz + rad_push, 0.08), -0.65, 0.65);
            let up_slope = clamp(rad_push * (1.85 + 1.45 * fh) / max(0.32, 1.25 - local.y), 0.0, 0.72);
            v_nrm = normalize(v_nrm - tan_dir * fl_slope + vec3(0.0, up_slope, 0.0));
        }
    }

    var p = mesh_functions::mesh_position_local_to_world(m, vec4(local, 1.)).xyz;
    o.next_view = vec4(0., 0., 0., kind);
    o.uv = v.uv;
    if !close {
        let right = vec2(to_eye.y, -to_eye.x) / max(dist, 0.01);
        let azimuth = (atan2(right.y, right.x) + v.color.y) * 1.273239545;
        let sector = floor(azimuth);
        o.uv = tile(sector, kind, v.uv);
        o.next_view = vec4(tile(sector + 1., kind, v.uv), smoothstep(.12, .88, fract(azimuth)), kind);
        local = vec3((v.uv.x - 0.5) * 5.333, 4.86 - v.uv.y * 5.12, 0.);
        p = root + vec3(right.x * local.x * v.color.z, local.y, right.y * local.x * v.color.z) * v.color.x;
    }
    let height = clamp(local.y * 0.22, 0., 1.);
    let crown = smoothstep(.16, .96, height);
    let tip = vec2(seed - .5, fract(seed * 7.3) - .5);
    let bend_amt = select(select(select(select(1.8, .82, is_birch), .95, is_alder), 1.10, is_maple), .58, is_pine);
    let tilt_amt = select(select(select(select(.55, .26, is_birch), .30, is_alder), .34, is_maple), .18, is_pine);
    let sway_mul = select(select(select(select(0.86, 1.38, is_birch), .92, is_alder), 1.06, is_maple), .76, is_pine);
    let flutter_mul = select(select(select(select(1., 1.35, is_birch), 1.05, is_alder), 1.18, is_maple), .60, is_pine);
    p += vec3(tip.x, (seed - .5) * .55, tip.y) * crown * bend_amt;
    p.y += (p.x - root.x) * (.5 - seed) * tilt_amt * crown;
    if !close { p.y -= smoothstep(130., 340., dist) * .84; }

    // Reconstruct wind.rs prevailing direction and match the meadow's travelling gusts.
    let time = globals.time;
    let angle = .56 + .24 * sin(time * .045);
    let dir = vec2(cos(angle), sin(angle));
    let crosswind = vec2(-dir.y, dir.x);
    let strength = min(sky.w, 1.8);
    let gust = local_wind_gust(root.xz, time, dir * strength, .42);
    let pressure = dot(dir, gust);
    let phase = dot(root.xz, dir) * .078 - time * .56 + seed * 1.4;
    let sway = dir * (.072 + .068 * sin(phase)) + .058 * gust;
    let lean = sway * strength * height * height * sway_mul;
    p += vec3(lean.x, -dot(lean, lean) * .04, lean.y);
    if close {
        let arm = p.xz - root.xz;
        let reach = saturate(length(local.xz) * .53) * crown * (1. - smoothstep(CLOSE_NEAR, CLOSE_FAR, dist));
        let branch = sin(dot(arm, vec2(1.05, .65)) + local.y * 1.45 - time * 1.25 + seed * 6.28);
        let flex = reach * strength * (.46 + .44 * pressure) * sway_mul;
        let twist = vec2(-arm.y, arm.x) * (.011 * branch * flex);
        p += vec3(twist.x, .042 * branch * flex, twist.y);
        if v.color.y > .5 {
            let edge = saturate(v.uv.x + .8 * abs(v.uv.y));
            let ripple = sin(dot(p, vec3(2.8, 4.1, 2.5)) - time * 4.8 + phase);
            let flutter = ripple * edge * flutter_mul * strength * height * (.008 + .009 * pressure);
            p += vec3(crosswind.x, .74, crosswind.y) * flutter;
        }
    }
    let variation = fract(dot(root.xz, vec2(0.315, 0.723)));
    o.data = vec4(v.color.xy, variation, select(dist, -max(.001, dist), close));
    o.axis = vec3(local.x, local.y - 2.65, local.z);
    if close { o.axis = normalize((m * vec4(v_nrm, 0.)).xyz + vec3(.00001)); }
    o.local_p = local;
    o.p = p;
    o.clip = position_world_to_clip(p);
    // Extended 3D close-tree radius (26-34 m crossfade) and 435 m billboard cutoff.
    if (!close && (dist < CLOSE_NEAR || dist > 435.)) || (close && dist > CLOSE_FAR) { o.clip = vec4(0., 0., -1., 1.); }
    return o;
}

@fragment
fn fragment(i: Out) -> @location(0) vec4<f32> {
    let dist = abs(i.data.w);
    let close = i.data.w < 0.;
    let px = fract(52.982 * fract(dot(i.clip.xy, vec2(.06711056, .00583715))));
    // Coordinated 26-34 m close-3D-to-billboard crossfade.
    if (smoothstep(CLOSE_NEAR, CLOSE_FAR, dist) > px) == close { discard; }

    let far_fade = smoothstep(355., 435., dist);
    var tone = i.data.x;
    var leaf = i.data.y;
    var coverage = 1.;
    var tex_depth = 0.5;
    var N = normalize(i.axis + vec3(.001));
    let V = normalize(view.world_position - i.p);
    let kind = i.next_view.w;
    let is_birch = kind > 2.5 && kind < 3.5;
    let is_alder = kind > 3.5 && kind < 4.5;
    let is_maple = kind > 4.5 && kind < 5.5;
    let is_pine = kind > 5.5;

    if !close {
#ifdef WEB_PERF
        let side_uv = select(i.uv, i.next_view.xy, i.next_view.z > 0.5);
        let tex = textureSampleLevel(atlas, samp, side_uv, 0.);
#else
        let a = textureSampleLevel(atlas, samp, i.uv, 0.);
        let b = textureSampleLevel(atlas, samp, i.next_view.xy, 0.);
        let tex = mix(a, b, i.next_view.z);
#endif
        // BUG-02: dissolve far trees softly into aerial haze instead of noisy dot static.
        // Erode wispy outer alpha edges first while keeping final dither strictly inside the misted tail.
#ifdef MULTISAMPLED
        let a_lo = mix(.12, .42, far_fade);
        let a_hi = mix(.62, .88, far_fade);
        coverage = smoothstep(a_lo, a_hi, tex.a) * (1. - smoothstep(365., 435., dist));
        if coverage <= 0.002 || px < smoothstep(406., 435., dist) { discard; }
#else
        if tex.a < mix(.28, .64, far_fade) + .16 * px || px < smoothstep(394., 435., dist) { discard; }
#endif
        let inv_a = 1. / max(tex.a, 0.001);
        tone = tex.r * inv_a;
        leaf = tex.g * inv_a;
        tex_depth = tex.b * inv_a;
        let lateral = normalize(vec3(V.z, 0., -V.x));
        let axis_y = select(i.axis.y * 0.18, i.axis.y, leaf > 0.5);
        let depth_z = select(max((tex_depth - .38) * 3.8, 0.45), (tex_depth - .5) * 5., leaf > 0.5);
        N = normalize(lateral * i.axis.x + vec3(0., axis_y, 0.) + V * depth_z);
    }

    var leaf_vein = 0.;
    var leaf_edge = 0.;
    var pine_twig = 0.;
    var leaf_tip_weather = 0.;
    if close && leaf > 0.5 {
        let u = i.uv.x;
        let side_t = normalize(cross(N, vec3(0., 1., 0.001)) + vec3(.001));
        let up_t = normalize(cross(side_t, N));
        if is_pine {
            // Highland Spruce / Fir needle spray: dense radiating needles angling forward along a woody twig.
            let v = i.uv.y - 0.018 * sin(u * 3.14159);
            let span = abs(v);
            let stem_w = mix(0.056, 0.014, u);
            let shoot_u = u - span * 0.62;
            let needle_phase = shoot_u * 23.0 + select(0.0, 0.44, v > 0.0);
            let needle_f = fract(needle_phase);
            let needle_tooth = 1.0 - abs(needle_f * 2.0 - 1.0);
            let env = smoothstep(0.02, 0.16, u) * pow(max(1.0 - u * 0.94, 0.0), 0.54) * 0.92;
            let tuft = 0.78 + 0.22 * sin(u * 13.5);
            let shape = env * tuft * (0.44 + 0.56 * needle_tooth);
#ifdef MULTISAMPLED
            let edge = max(stem_w - span, min(shape - span, .988 - u));
            coverage = clamp(.5 + edge / max(fwidth(edge), .001), 0., 1.);
            if coverage <= 0. { discard; }
#else
            if span > stem_w && (span > shape || u > .988) { discard; }
#endif
            pine_twig = (1. - smoothstep(stem_w * 0.72, stem_w * 1.28, span)) * (1. - smoothstep(0.84, 0.96, u));
            leaf_edge = clamp(u * 0.72 + (span / max(shape, 0.05)) * 0.35, 0., 1.);
            leaf_vein = needle_tooth;
            // Fine cylindrical needle glint modulation along each comb needle
            let needle_tilt = (needle_f - 0.5) * 0.62 + select(-0.22, 0.22, v > 0.0) * (1. - pine_twig);
            N = normalize(N + side_t * needle_tilt + up_t * (needle_tooth * 0.22 - 0.08));
            tone *= (.74 + .32 * needle_tooth + .16 * u);
        } else {
            // Broadleaf silhouettes: oaks, airy birch diamonds, serrated alder, palmately-lobed maple.
            let curve = select(select(select(.03, .045, is_birch), .025, is_alder), .030, is_maple);
            let v = i.uv.y - curve * sin(u * 3.14159);
            let span = abs(v);
            let freq = select(select(select(3.6 + .48 * kind, 5.4, is_birch), 4.8, is_alder), 4.2, is_maple);
            let side = fract((u - span * .38) * freq + select(.0, .2, v > .0));
            var blade = 4. * side * (1. - side);
            if is_alder {
                blade *= 0.90 + 0.12 * abs(sin(side * 18.85));
            } else if is_maple {
                blade *= 0.76 + 0.30 * abs(sin(side * 9.42));
            }
            let shape_mul = select(select(select(1.72, 1.42, is_birch), 1.62, is_alder), 1.54, is_maple);
            let shape = min(u, .85 * (1. - u)) * shape_mul;
            let stem = select(select(.022, .018, is_birch), .020, is_alder);
#ifdef MULTISAMPLED
            let edge = max(stem - span, min(blade * shape + .025 - span, .988 - u));
            coverage = clamp(.5 + edge / max(fwidth(edge), .001), 0., 1.);
            if coverage <= 0. { discard; }
#else
            if span > stem && (span > blade * shape + .025 || u > .988) { discard; }
#endif
            leaf_vein = 1. - smoothstep(.0, .09, abs(side - .5));
            leaf_edge = clamp(span / max(blade * shape + .025, .02), 0., 1.);
            // Crisp serration, midrib fold & lateral chevron vein normal sculpting for specular sparkle.
            let lat_vein = sin((side * 14.0 - span * 16.0) * 3.14159);
            let cup_tilt = (side - .5) * .54 + select(-.22, .22, v > .0) * leaf_edge + lat_vein * .08;
            N = normalize(N + side_t * cup_tilt + up_t * (leaf_vein * .18 + lat_vein * .06));
            leaf_tip_weather = smoothstep(0.76, 1.0, leaf_edge) * smoothstep(0.55, 0.96, u);
            tone *= (.66 + .44 * side + .18 * leaf_vein + .06 * lat_vein) * (.76 + .24 * u);
        }
    }

    let hue = i.data.z;
    let day = clamp(sun.w, 0., 1.);
    let dusk = (1. - smoothstep(.09, .38, sun.y)) * day;
    let overcast = smoothstep(.56, .92, sky.z);
    let wet = smoothstep(.72, .96, sky.z);
    let sun_dir = normalize(sun.xyz);
#ifdef WEB_PERF
    let cd = 0.5;
#else
    let cd = textureSampleLevel(clouds, samp, fract(cloud_plane(i.p, sun_dir) - sky.xy), 0.).r;
#endif

    // 3. Volumetric 3D spherical crown depth, deep shaded interior pockets, and vibrant sunlit outer clusters.
    var crown_vec: vec3<f32>;
    if close {
        let c_center = select(vec3(0., 2.62, 0.), vec3(0., 2.30, 0.), is_pine);
        let c_rad = select(vec3(1.62, 1.52, 1.62), vec3(1.42, 2.15, 1.42), is_pine);
        crown_vec = (i.local_p - c_center) / c_rad;
    } else {
        let c_rad_xy = select(vec2(1.62, 1.52), vec2(1.42, 2.05), is_pine);
        crown_vec = vec3(i.axis.x / c_rad_xy.x, i.axis.y / c_rad_xy.y, (tex_depth - 0.5) * 1.65);
    }
    let r_crown = length(crown_vec);
    let c_dir = normalize(crown_vec + vec3(0., 0.001, 0.));
    let crown_shell = smoothstep(0.24, 1.04, r_crown);
    let crown_sun = smoothstep(-0.52, 0.68, dot(c_dir, sun_dir));
    let crown_top = smoothstep(0.65, 4.35, i.local_p.y);

    // Per-cluster / per-branch organic hue & luminance variation (kills flat green blobs!).
    let cl_coord = select(i.p * 0.42, i.local_p * 1.85 + vec3(hue * 17.3, 0.0, hue * 9.1), close);
#ifdef WEB_PERF
    let cl_n = select(0.55, vnoise3(cl_coord), close);
#else
    let cl_n = vnoise3(cl_coord);
#endif
    let outer_fresh = saturate(crown_shell * 0.62 + crown_top * 0.22 + (cl_n - 0.35) * 0.55);

    // High-contrast Austin West-inspired foliage palettes: deep dark-emerald shaded core -> fresh sunlit emerald-lime outer lobes.
    let oak_core = mix(vec3(.018, .054, .019), vec3(.036, .078, .024), hue);
    let oak_sun = mix(vec3(.074, .156, .034), vec3(.126, .196, .046), hue * hue);
    let oak_base = mix(oak_core, oak_sun, outer_fresh);
    let oak_tint = oak_base * select(select(vec3(1.), vec3(.80, .92, 1.08), kind > .5), vec3(1.12, 1.08, .92), kind > 1.5);

    let birch_core = vec3(.036, .098, .028);
    let birch_sun = mix(vec3(.098, .196, .048), vec3(.152, .232, .062), hue);
    let birch_tint = mix(birch_core, birch_sun, outer_fresh);

    let alder_core = vec3(.014, .048, .018);
    let alder_sun = mix(vec3(.046, .122, .032), vec3(.076, .152, .040), hue);
    let alder_tint = mix(alder_core, alder_sun, outer_fresh);

    let maple_core = mix(vec3(.044, .086, .020), vec3(.086, .096, .024), hue);
    let maple_sun = mix(vec3(.112, .168, .034), vec3(.215, .172, .038), hue);
    let maple_crown_warm = smoothstep(1.8, 4.3, i.local_p.y) * 0.45;
    let maple_tint = mix(mix(maple_core, maple_sun, outer_fresh), maple_sun * vec3(1.18, 0.96, 0.78), maple_crown_warm);

    // Highland Spruce / Fir: rich deep highland evergreen core + bright young spruce-emerald outer new-growth shoot tips.
    let pine_core = mix(vec3(.011, .036, .018), vec3(.018, .050, .024), hue);
    let pine_mid = mix(vec3(.024, .072, .028), vec3(.038, .094, .034), hue);
    let pine_tip = vec3(.068, .148, .042);
    let tip_fresh = select(
        smoothstep(0.60, 1.0, outer_fresh) * 0.55,
        smoothstep(0.48, 0.95, leaf_edge) * (0.35 + 0.65 * outer_fresh),
        close
    );
    var pine_tint = mix(mix(pine_core, pine_mid, outer_fresh), pine_tip, tip_fresh * 0.72);
    // Woody reddish-brown center twig inside close conifer needle sprays.
    pine_tint = mix(pine_tint, vec3(.105, .052, .028), pine_twig);

    var tint = select(
        select(select(select(oak_tint, birch_tint, is_birch), alder_tint, is_alder), maple_tint, is_maple),
        pine_tint,
        is_pine
    );
    // Subtle sun-kissed leaf-tip weathering / edge crispness on outer broadleaf blades.
    if close && leaf > 0.5 && !is_pine {
        tint = mix(tint, tint * vec3(1.24, 1.18, 0.78), leaf_tip_weather * 0.35);
    }

    let base_fissure = smoothstep(0.04, 0.44, i.local_p.y);
    // Distant bark albedos calibrated to close-up bark texture linear means for seamless 26-34 m fade.
    let birch_far_bark = mix(vec3(.19, .18, .16), vec3(.66, .64, .58), base_fissure);
    let alder_far_bark = vec3(.055, .051, .015);
    let maple_far_bark = vec3(.212, .185, .104);
    let pine_far_bark = vec3(.118, .034, .012);
    var bark = select(
        select(select(select(vec3(.083, .065, .045), birch_far_bark, is_birch), alder_far_bark, is_alder), maple_far_bark, is_maple),
        pine_far_bark,
        is_pine
    );

    // 2. Deep-fissured multi-tap Sobel normal-mapped bark + furrow cavity AO + creeping ground moss.
    var furrow_dip = 0.0;
    var bark_cavity_ao = 1.0;
    if close && leaf < 0.5 {
        let w = N.x * N.x;
        let uv_scale = select(
            select(select(select(vec2(.73, .48), vec2(.95, .62), is_birch), vec2(.86, .56), is_alder), vec2(.82, .54), is_maple),
            vec2(.92, .58),
            is_pine
        );
        let uv_x = fract(i.p.zy * uv_scale);
        let uv_z = fract(i.p.xy * uv_scale);
        let t_w = w / max(.001, w + N.z * N.z);
        let do_relief = dist < 28.0;
        let step_uv = vec2(mix(0.0024, 0.0058, smoothstep(4., 26., dist)));

        var bx: vec3<f32>;
        var bz: vec3<f32>;
        var rx = vec4(0., 0., 0., 0.5);
        var rz = vec4(0., 0., 0., 0.5);

        if is_birch {
            bx = textureSampleLevel(birch_wood, samp, uv_x, 0.).rgb;
            bz = textureSampleLevel(birch_wood, samp, uv_z, 0.).rgb;
            if do_relief {
                if t_w > 0.10 { rx = bark_relief(birch_wood, uv_x, step_uv, lum_of(bx)); }
                if t_w < 0.90 { rz = bark_relief(birch_wood, uv_z, step_uv, lum_of(bz)); }
            }
            let papery = mix(bz, bx, t_w) * 0.90;
            bark = mix(papery * vec3(.22, .20, .17), papery, base_fissure);
            tone = .76 + .12 * N.y;
        } else if is_alder {
            bx = textureSampleLevel(alder_wood, samp, uv_x, 0.).rgb;
            bz = textureSampleLevel(alder_wood, samp, uv_z, 0.).rgb;
            if do_relief {
                if t_w > 0.10 { rx = bark_relief(alder_wood, uv_x, step_uv, lum_of(bx)); }
                if t_w < 0.90 { rz = bark_relief(alder_wood, uv_z, step_uv, lum_of(bz)); }
            }
            bark = mix(bz, bx, t_w) * 1.45;
            tone = .70 + .12 * N.y;
        } else if is_maple {
            bx = textureSampleLevel(maple_wood, samp, uv_x, 0.).rgb;
            bz = textureSampleLevel(maple_wood, samp, uv_z, 0.).rgb;
            if do_relief {
                if t_w > 0.10 { rx = bark_relief(maple_wood, uv_x, step_uv, lum_of(bx)); }
                if t_w < 0.90 { rz = bark_relief(maple_wood, uv_z, step_uv, lum_of(bz)); }
            }
            bark = mix(bz, bx, t_w) * 0.72;
            tone = .74 + .12 * N.y;
        } else if is_pine {
            bx = textureSampleLevel(pine_wood, samp, uv_x, 0.).rgb;
            bz = textureSampleLevel(pine_wood, samp, uv_z, 0.).rgb;
            if do_relief {
                if t_w > 0.10 { rx = bark_relief(pine_wood, uv_x, step_uv, lum_of(bx)); }
                if t_w < 0.90 { rz = bark_relief(pine_wood, uv_z, step_uv, lum_of(bz)); }
            }
            bark = mix(bz, bx, t_w) * 1.15;
            tone = .74 + .12 * N.y;
        } else {
            bx = textureSampleLevel(wood, samp, uv_x, 0.).rgb;
            bz = textureSampleLevel(wood, samp, uv_z, 0.).rgb;
            if do_relief {
                if t_w > 0.10 { rx = bark_relief(wood, uv_x, step_uv, lum_of(bx)); }
                if t_w < 0.90 { rz = bark_relief(wood, uv_z, step_uv, lum_of(bz)); }
            }
            bark = mix(bz, bx, t_w) * 1.30;
            tone = .72 + .12 * N.y;
        }

        if do_relief {
            let relief_fade = 1. - smoothstep(18., 28., dist);
            let bump_str = select(select(3.6, 1.85, is_birch), 4.4, is_pine) * relief_fade;
            let dh_x = rz.x * (1. - t_w);
            let dh_z = rx.x * t_w;
            let dh_y = mix(rz.y, rx.y, t_w);
            let tx = normalize(vec3(1., 0., 0.) - N * N.x + vec3(0.0001));
            let tz = normalize(vec3(0., 0., 1.) - N * N.z + vec3(0.0001));
            let ty = normalize(vec3(0., 1., 0.) - N * N.y + vec3(0.0001));
            let pert = (tx * dh_x + tz * dh_z + ty * dh_y) * bump_str;
            N = normalize(N - clamp(pert, vec3(-0.72), vec3(0.72)));

            let cavity = mix(rz.z, rx.z, t_w);
            let h_c = mix(rz.w, rx.w, t_w);
            furrow_dip = clamp(-cavity * 5.8, 0.0, 1.0) * relief_fade;
            let dark_crack = smoothstep(0.04, 0.34, h_c);
            bark_cavity_ao = (1.0 - 0.44 * furrow_dip) * (0.66 + 0.40 * dark_crack);
        } else {
            let b_lum = lum_of(bark);
            bark_cavity_ao = 0.78 + 0.32 * clamp(b_lum * 2.2, 0., 1.);
        }

        // Concave hollows between root buttress lobes get rich contact cavity darkening.
        if i.local_p.y < 1.25 {
            let r_xz = length(i.local_p.xz);
            let fh = 1. - smoothstep(-0.08, 1.25, i.local_p.y);
            let root_hollow = smoothstep(0.32, 0.08, r_xz) * fh * (1. - smoothstep(0.08, 0.45, N.y));
            bark_cavity_ao *= 1.0 - 0.32 * root_hollow;
        }
        tone *= bark_cavity_ao;
    }

    // Organic creeping ground moss on lower trunks, upward-facing root flares (N.y > 0.15), and shaded sides.
    var moss_mask = 0.0;
#ifdef WEB_PERF
    if close && leaf < 0.5 && i.local_p.y < 2.6 {
#else
    if leaf < 0.5 && i.local_p.y < 2.6 {
#endif
        let m_n1 = vnoise3(i.p * 1.45);
        let m_n2 = vnoise3(i.p * 4.4 + vec3(7.1, -3.4, 5.2));
        let m_noise = m_n1 * 0.62 + m_n2 * 0.38;
        let base_climb = 1. - smoothstep(0.06, 1.45 + 0.65 * m_n1, i.local_p.y);
        let up_root = smoothstep(0.15, 0.54, N.y) * (1. - smoothstep(0.35, 2.25, i.local_p.y));
        let n_xz = normalize(N.xz + vec2(0.0001));
        let shade_side = smoothstep(0.28, -0.52, dot(n_xz, sun_dir.xz)) * (1. - smoothstep(0.30, 2.15, i.local_p.y));
        let sp_moss = select(
            select(select(select(1.0, 0.36, is_birch), 1.15, is_alder), 0.78, is_maple),
            0.96,
            is_pine
        );
        let raw_moss = base_climb * 0.88 + up_root * 0.85 + shade_side * 0.34 + furrow_dip * 0.28 + (m_noise - 0.48) * 0.72;
        moss_mask = smoothstep(0.42, 0.78, raw_moss) * sp_moss * (1. - leaf);
        let moss_col = mix(vec3(.032, .084, .018), vec3(.104, .178, .036), saturate(m_noise * 0.72 + up_root * 0.35));
        bark = mix(bark, moss_col, moss_mask * 0.88);
    }

    let wrap_amt = mix(0.04 + 0.16 * moss_mask, 0.20, leaf);
    let ndl = max(0., (dot(N, sun_dir) + wrap_amt) / (1. + wrap_amt));
    let trunk_wrap_amt = select(select(select(select(0., 0.34, is_birch), 0.08, is_alder), 0.14, is_maple), 0.08, is_pine);
    let trunk_wrap = select(0., trunk_wrap_amt, !close && leaf < 0.5);
    let cloud_sh = 1. - .42 * day * smoothstep(.84 - sky.z, 1.12 - sky.z, cd);
    let lit = cloud_sh * (1. - .45 * overcast) * max(ndl, trunk_wrap);

    let N_sky = normalize(mix(N, vec3(N.x * .55, max(N.y, .22), N.z * .55), leaf * .55));
    let day_ir = vec3(.209424, .260891, .367083) + vec3(.067170, .088842, .120590) * N_sky.x + vec3(.211683, .262582, .372720) * N_sky.y + vec3(-.059156, -.080388, -.113399) * N_sky.z;
    let dusk_ir = vec3(.309567, .311636, .320766) + vec3(.064866, .052850, .036904) * N_sky.x + vec3(.255104, .272551, .301435) * N_sky.y + vec3(-.126480, -.096465, -.059008) * N_sky.z;
    let night_ir = vec3(.024, .038, .066) + vec3(.014, .022, .040) * max(N_sky.y, 0.);
    let day_fill = max(mix(day_ir, dusk_ir, dusk), vec3(.05 + .05 * leaf)) * mix(vec3(1.), vec3(.78, .82, .87), overcast * .55);
    let sky_fill = mix(night_ir, day_fill, day);
    let direct = mix(vec3(.15, .22, .38), mix(vec3(1.82, 1.58, 1.22), vec3(2.22, .98, .40), dusk), day);

    // Warm backlit chlorophyll translucency (vivid lime-gold rim glow on sunlit outer leaves!).
    let back = max(dot(-V, sun_dir), 0.);
    let trans_mul = select(select(select(select(1.12, 1.34, is_birch), 0.96, is_alder), 1.38, is_maple), 0.68, is_pine);
    let thin_rim = mix(0.45, 1.0, select(crown_shell, max(leaf_edge, crown_shell * 0.78), close));
    let trans_scalar = leaf * (0.04 + 0.44 * back * back + 0.16 * pow(back, 5.0))
        * (0.30 + 0.70 * max(-dot(N, sun_dir), 0.15))
        * thin_rim * trans_mul * day * (1. - .55 * overcast) * cloud_sh;
    let chloro_tint = select(vec3(1.22, 1.44, 0.36), vec3(0.76, 1.24, 0.42), is_pine);
    let transmitted_rgb = direct * chloro_tint * trans_scalar;

    // Waxy cuticle leaf specular + crisp sky glint + damp moss velvet sheen.
    let H = normalize(sun_dir + V);
    let ndh = max(dot(N, H), 0.);
    let fres = pow(1. - clamp(dot(N, V), 0., 1.), 4.);
    let spec_pow = mix(mix(14., 28., leaf), 38., wet);
    let bark_spec_damp = (1. - 0.65 * furrow_dip) * (1. - 0.72 * moss_mask);
    let spec_str = (leaf * select(.24, .18, is_pine) + (1. - leaf) * .045 * bark_spec_damp + wet * (.14 + .16 * leaf)) * (.45 + .55 * fres);
    let spec = pow(ndh, spec_pow) * spec_str * cloud_sh * (1. - .4 * overcast);
    let sky_glint = fres * sky_fill * (leaf * select(.24, .17, is_pine) + moss_mask * .16 + wet * .24) * smoothstep(-.12, .72, N.y);

    // Porous rain darkening + grounded root-collar moisture.
    let collar_damp = (1. - smoothstep(.02, .34, i.local_p.y)) * (1. - leaf);
    let wet_bark = bark * mix(1., .76, collar_damp * .55) * mix(1., .58, wet);
    let wet_leaf = tint * mix(1., .82, wet);
    let albedo = mix(wet_bark, wet_leaf, leaf);

    // Grounded root-collar contact shadow + high-contrast volumetric crown core AO & sun penetration.
    let root_tight = smoothstep(.00, .38, i.local_p.y);
    let root_broad = smoothstep(.04, 1.22, i.local_p.y);
    let down_flare = smoothstep(.25, -.38, N.y) * (1. - root_tight);
    let trunk_amb_ao = mix(.22, 1., root_tight * 0.68 + root_broad * 0.32) * (1. - .34 * down_flare);
    let trunk_sun_ao = mix(.16, 1., smoothstep(.02, .56, i.local_p.y)) * (1. - .44 * down_flare);

    let leaf_base_ao = mix(.66, 1., smoothstep(.22, 1.15, i.local_p.y));
    let crown_amb_ao = mix(0.30, 1.10, crown_shell * 0.74 + crown_top * 0.26) * leaf_base_ao;
    let crown_sun_ao = mix(0.18, 1.18, crown_shell * (0.44 + 0.56 * crown_sun)) * leaf_base_ao;

    let contact_amb = mix(trunk_amb_ao, crown_amb_ao, leaf);
    let contact_sun = mix(trunk_sun_ao, crown_sun_ao, leaf);
    // Cool deep-emerald sky-bounce tint inside deep shaded crown interiors.
    let core_cool = mix(vec3(.78, .92, 1.00), vec3(1.0), mix(1.0, crown_shell, leaf));

    let light = sky_fill * core_cool * mix(1.04, 1.30, leaf) * contact_amb
        + direct * lit * contact_sun
        + transmitted_rgb * mix(0.55, 1.15, crown_shell);
    let ao_depth = mix(.26 + tone * 1.08, .20 + tone * 1.18, leaf);
    var col = albedo * light * ao_depth + direct * spec * contact_sun + sky_glint * contact_amb;

    // BUG-02: dissolve far billboards cleanly into atmospheric aerial haze before the dither cutoff.
    let horizon_align = smoothstep(-0.14, 0.04, -V.y);
    let air_dist = mix(dist, mix(1350., 5200., horizon_align), far_fade * far_fade);
    let misted = valley_air(col, view.world_position, -V, air_dist, i.clip.xy, sun, sky.xyz, clouds, samp, clouds, false);
    return vec4(misted, coverage);
}
