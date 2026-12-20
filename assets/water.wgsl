#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::{view, globals}

@group(#{MATERIAL_BIND_GROUP}) @binding(1) var panorama:texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var panorama_sampler:sampler;
fn hash(p: vec2<f32>) -> f32 {
    let a = fract(p.xyx * vec3(0.1031, 0.1030, 0.0973));
    let b = a + dot(a, a.yzx + 33.33);
    return fract((b.x + b.y) * b.z);
}

// Value and analytic slope from the same four wave samples.
fn swell(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f*f*(3.0 - 2.0*f);
    let du = 6.0*f*(1.0 - f);
    let a = hash(i);
    let b = hash(i + vec2(1.0, 0.0));
    let c = hash(i + vec2(0.0, 1.0));
    let d = hash(i + vec2(1.0, 1.0));
    let lo = mix(a, b, u.x);
    let hi = mix(c, d, u.x);
    return vec3(mix(lo, hi, u.y), du.x*mix(b-a, d-c, u.y), du.y*(hi-lo));
}

// A distant treeline proxy. Fade it out looking offshore at the south beach.
fn canopy(x: f32, elevation: f32, blur: f32) -> f32 {
    let cell = floor(x);
    let seed = hash(vec2(cell, 9.2));
    let width = abs(fract(x) - 0.5);
    let height = (0.10 + 0.22*seed) * (1.0 - 1.45*width);
    let edge = height + 0.09*swell(vec2(x*0.15, 7.4)).x;
    return 1.0 - smoothstep(edge-blur, edge+blur, elevation);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz;
    let t = globals.time;
    let eye = view.world_position - in.world_position.xyz;
    let v = normalize(eye);
    let distance_to_eye = length(eye);
    let footprint = length(fwidth(p));
    let inland = 1.0 - smoothstep(174.0, 238.0, max(abs(p.x), abs(p.y)));
    let drift = vec2(0.13, mix(-0.31, 0.48, inland)) * t;
    let turn = mat2x2<f32>(vec2(0.8, 0.6), vec2(-0.6, 0.8));
    let long_wave = swell(turn * (p-drift) * vec2(0.85, 1.65));
    let q = p - drift + 0.13*long_wave.yz;
    let ripples = swell(q * vec2(3.8, 7.3) + vec2(0.21, 0.32)*t);
    let detail = swell(turn * q * vec2(12.0, 21.0) - vec2(0.6, 0.3)*t);
    let slope = transpose(turn)*long_wave.yz*0.036
        + ripples.yz*0.045*(1.0-smoothstep(0.035, 0.26, footprint))
        + transpose(turn)*detail.yz*0.029*(1.0-smoothstep(0.008, 0.08, footprint));
    let normal = normalize(vec3(slope.x, mix(0.76, 1.35, inland), slope.y));
    let r = reflect(-v, normal);
    let facing = clamp(dot(v, normal), 0.0, 1.0);
    let fresnel = 0.021 + 0.979*pow(1.0-facing, 5.0);
    let sun = normalize(vec3(-0.6, 0.45, -0.75));
    let alignment = clamp(dot(r, sun), 0.0, 1.0);
    let warmth = vec3(1.0, 0.83, 0.57);
    let haze = vec3(0.59, 0.70, 0.78);
    let sky = mix(haze, vec3(0.055, 0.195, 0.38), sqrt(max(r.y, 0.0)))
        + warmth*0.38*pow(alignment, 12.0);
    let bearing = atan2(r.x, -r.z + 0.00001);
    let trees = bearing*13.0 + dot(p, vec2(0.21, 0.17));
    let blur = 0.018 + 0.08*min(1.0, footprint);
    let cover = max(canopy(trees, r.y, blur), canopy(trees*0.79+8.0, r.y, blur));
    let bank = mix(max(0.0, -r.z), 1.0, inland) * (1.0-smoothstep(235.0, 300.0, length(p)));
    let horizon=textureSample(panorama,panorama_sampler,vec2(0.5+bearing/6.283185,0.49-asin(clamp(r.y,-1.,1.))/3.14159)).rgb;
    let reflection = mix(horizon*vec3(0.58,0.72,0.84),vec3(0.016,0.033,0.022),cover*bank*0.55);
    let body = mix(vec3(0.008, 0.070, 0.085), vec3(0.027, 0.066, 0.048), inland);
    let sparkle = 3.2*pow(alignment, 1450.0) + 0.16*pow(alignment, 130.0);
    let color = mix(body, reflection, fresnel) + warmth*sparkle*(1.0-0.85*cover*bank);
    let fog = 1.0-exp(-distance_to_eye*0.0025);
    let opacity = mix(0.39, 0.98, smoothstep(0.0, 0.89, 1.0-facing));
    return vec4(mix(color, haze, fog), opacity);
}
